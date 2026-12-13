use heck::ToUpperCamelCase;
use proc_macro::TokenStream;
use proc_macro_crate::{FoundCrate, crate_name};
use proc_macro2::Span;
use quote::{ToTokens, format_ident, quote};
use syn::{
    Attribute, Error, Expr, FnArg, Generics, Ident, ImplItem, ImplItemFn, Lit, LitBool, Meta,
    MetaNameValue, Path, ReturnType, Token, Type, TypeGenerics, parse::Parser, parse_quote,
    punctuated::Punctuated, visit::Visit,
};
use synbounds::BoundGenerics;

struct ChanchanDelegate {
    name: Ident,
    mpsc_ty: Path,
    delegate_funcs: Vec<proc_macro2::TokenStream>,
    async_channel: bool,
}

struct DelegateCtx<'a, 'b> {
    enum_name: &'a Ident,
    oneshot_ty_path: &'a Path,
    bound_ty_generics: &'a TypeGenerics<'b>,
    crate_path: &'a proc_macro2::TokenStream,
}

struct MsgInfo<'a> {
    func: &'a ImplItemFn,
    return_type: &'a Type,
    msg_name: &'a Ident,
    delegate_args: &'a [proc_macro2::TokenStream],
    send_args: &'a [Ident],
}


impl ChanchanDelegate {
    fn generate(&self, enum_name: &Ident, bound_generics: &Generics) -> proc_macro2::TokenStream {
        let delegate_name = &self.name;
        let sender_type = &self.mpsc_ty;
        let (bound_impl_generics, bound_ty_generics, bound_where_clause) =
            bound_generics.split_for_impl();
        let delegate_funcs = &self.delegate_funcs;
        quote! {
            #[derive(Clone)]
            struct #delegate_name #bound_generics {
                channel: #sender_type <#enum_name #bound_ty_generics>
            }

            impl #bound_impl_generics #delegate_name #bound_ty_generics #bound_where_clause {
                #(#delegate_funcs)*
            }
        }
    }

    fn add_func(&mut self, ctx: &DelegateCtx<'_, '_>, msg: &MsgInfo<'_>) {
        let DelegateCtx { enum_name, oneshot_ty_path, bound_ty_generics, crate_path } = *ctx;
        let MsgInfo { func, return_type, msg_name, delegate_args, send_args } = *msg;

        let sender_type = &self.mpsc_ty;
        let func_name = &func.sig.ident;
        let oneshot_type = quote! { #oneshot_ty_path<#return_type> };

        if self.async_channel {
            let sender_type = quote! {
                <#sender_type <#enum_name #bound_ty_generics> as #crate_path::channels::AsyncMpscSender::<#enum_name::#bound_ty_generics>>
            };
            let oneshot_type_crate = quote! {
                <#oneshot_type as #crate_path::channels::AsyncOneshotSender::<#return_type>>
            };
            self.delegate_funcs.push(quote! {
                pub async fn #func_name (&self, #( #delegate_args ),*) -> ::core::result::Result<#return_type, #sender_type::ErrorAsync> {
                    let (tx, rx) = <#oneshot_type as #crate_path::channels::OneshotSender::<#return_type>>::create();
                    #sender_type::send_async(&self.channel, #enum_name::#msg_name(tx, #( #send_args ),*)).await?;
                    Ok(<#oneshot_type_crate::ReceiverAsync as #crate_path::channels::AsyncOneshotReceiver::<#return_type>>::recv_async(rx).await
                        .expect("chanchan: sender dropped before receiver — did you process the messages?"))
                }
            });
        } else {
            let sender_type = quote! {
                <#sender_type <#enum_name #bound_ty_generics> as #crate_path::channels::MpscSender::<#enum_name::#bound_ty_generics>>
            };
            let oneshot_type = quote! {
                <#oneshot_type as #crate_path::channels::OneshotSender::<#return_type>>
            };
            self.delegate_funcs.push(quote! {
                pub fn #func_name (&self, #( #delegate_args ),*) -> ::core::result::Result<#return_type, #sender_type::Error> {
                    let (tx, rx) = #oneshot_type::create();
                    #sender_type::send_sync(&self.channel, #enum_name::#msg_name(tx, #( #send_args ),*))?;
                    Ok(<#oneshot_type::Receiver as #crate_path::channels::OneshotReceiver::<#return_type>>::recv_sync(rx)
                        .expect("chanchan: sender dropped before receiver — did you process the messages?"))
                }
            });
        }
    }
}

fn get_crate_path() -> proc_macro2::TokenStream {
    match crate_name("chanchan") {
        Ok(FoundCrate::Itself) => quote!(crate),
        Ok(FoundCrate::Name(name)) => {
            let ident = Ident::new(&name, Span::call_site());
            quote!(::#ident)
        }
        Err(_) => quote!(::chanchan),
    }
}

fn parse_delegate(type_name: &Ident, attr: &Attribute) -> Result<ChanchanDelegate, syn::Error> {
    let metas: Vec<Meta> = if attr.meta.require_path_only().is_ok() {
        vec![]
    } else {
        attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)?
            .into_iter()
            .collect()
    };
    let mut name = format_ident!("{type_name}Delegate");
    let mut mpsc_ty_path = parse_quote!(::std::sync::mpsc::Sender);
    #[cfg(not(feature = "std_enabled"))]
    let mut default_mpsc = true;
    let mut async_channel = false;
    for meta in metas {
        match &meta {
            Meta::Path(path) if let Ok(ident) = path.require_ident() => {
                name = ident.clone();
            }
            Meta::NameValue(MetaNameValue {
                value: Expr::Path(mpsc_ty),
                path,
                ..
            }) if path.is_ident("mpsc") => {
                mpsc_ty_path = mpsc_ty.path.clone();
                #[cfg(not(feature = "std_enabled"))]
                {
                    default_mpsc = false;
                }
            }
            Meta::NameValue(MetaNameValue {
                value:
                    Expr::Lit(syn::ExprLit {
                        lit: Lit::Bool(LitBool { value, .. }),
                        ..
                    }),
                path,
                ..
            }) if path.is_ident("async_channel") => {
                async_channel = *value;
            }
            _ => {
                return Err(Error::new_spanned(
                    attr,
                    "Unexpected arg for `chanchan_delegate`",
                ));
            }
        }
    }

    #[cfg(not(feature = "std_enabled"))]
    if default_mpsc {
        return Err(Error::new_spanned(
            attr,
            "no `mpsc` implemetation provided, and the `std` feature of chanchan is disabled",
        ));
    }

    Ok(ChanchanDelegate {
        name,
        mpsc_ty: mpsc_ty_path,
        delegate_funcs: vec![],
        async_channel,
    })
}

/// Generate the messages, delegates and the message process function.
/// 
/// This is the main macro of this crate.
/// 
/// # Usage
/// ```text
/// #[chanchan] // This won't work without the feature `oneshot_crate`.
/// #[chanchan(oneshot=some_crate::oneshot::Sender)] // Implement the four traits for `oneshot` in [chanchan::channels] for this.
/// ```
/// 
/// You can add `#[chanchan_delegate]` under it.
/// ```text
/// #[chanchan_delegate] // The default one. No `#[chanchan_delegate]` also means a default one. Won't work without the feature `std`.
/// #[chanchan_delegate(MyCoolNameForDelegate)]
/// #[chanchan_delegate(MyCoolNameForAsyncDelegate, async_channel = true)] // Won't work cuz the default MPSC and oneshot implementation is not async.
/// #[chanchan_delegate(MyCoolNameForAsyncDelegate, mpsc = some_crate::mpsc::Sender)] // Implement the two traits for `mpsc` in [chanchan::channels] for this.
/// #[chanchan_delegate(MyCoolNameForAsyncDelegate, mpsc = some_async_crate::mpsc::Sender, async_channel = true)]
/// ```
/// 
/// Then you add `#[chanchan_msg]` on some functions. The function must have self receiver for the first param.
/// ```text
/// #[chanchan_msg]
/// fn do_sth(&mut self, arg1: usize) -> usize {
///     let original = self.num;
///     self.num = arg1;
///     return original;
/// }
/// ```
#[proc_macro_attribute]
pub fn chanchan(attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut errors: Option<Error> = None;
    let crate_path = get_crate_path();
    let mut input = syn::parse_macro_input!(item as syn::ItemImpl);
    let Some(type_name) = (match &*input.self_ty {
        Type::Path(type_path) => type_path.path.segments.last().map(|s| s.ident.clone()),
        _ => None,
    }) else {
        return Error::new_spanned(input.self_ty, "chanchan can't handle this type name")
            .to_compile_error()
            .into();
    };
    let metas = match Punctuated::<Meta, Token![,]>::parse_terminated.parse(attr) {
        Ok(m) => m,
        Err(e) => return e.into_compile_error().into(),
    };
    let mut oneshot_ty_path = parse_quote!(::oneshot::Sender);

    #[cfg(not(feature = "oneshot_enabled"))]
    let mut default_oneshot = true;
    #[cfg(not(feature = "oneshot_enabled"))]
    let meta_span = metas.span();
    for meta in metas {
        match &meta {
            Meta::NameValue(MetaNameValue {
                value: Expr::Path(oneshot_ty),
                path,
                ..
            }) if path.is_ident("oneshot") => {
                oneshot_ty_path = oneshot_ty.path.clone();
                #[cfg(not(feature = "oneshot_enabled"))]
                {
                    default_oneshot = false;
                }
            }
            _ => {
                return Error::new_spanned(meta, "Unexpected arg for `chanchan`")
                    .into_compile_error()
                    .into();
            }
        }
    }
    #[cfg(not(feature = "oneshot_enabled"))]
    if default_oneshot {
        let e = Error::new(
            meta_span,
            "no `oneshot` implemetation provided, and the `oneshot` feature of chanchan is disabled",
        );
        match &mut errors {
            Some(existing) => existing.combine(e),
            None => errors = Some(e),
        }
        return errors.unwrap().into_compile_error().into();
    }
    let mut delegate_types: Vec<_> = input
        .attrs
        .iter()
        .filter(|attr| attr.meta.path().is_ident("chanchan_delegate"))
        .map(|attr| parse_delegate(&type_name, attr))
        .filter_map(|attr| match attr {
            Ok(attr) => Some(attr),
            Err(e) => {
                match &mut errors {
                    Some(existing) => existing.combine(e),
                    None => errors = Some(e),
                }
                None
            }
        })
        .collect();

    if delegate_types.is_empty() {
        #[cfg(not(feature = "std_enabled"))]
        return Err(Error::new_spanned(
            attr,
            "the `std` feature of chanchan is disabled, thus the default delegate is unavailable",
        ));
        delegate_types.push(ChanchanDelegate {
            name: format_ident!("{type_name}Delegate"),
            mpsc_ty: parse_quote!(::std::sync::mpsc::Sender),
            delegate_funcs: vec![],
            async_channel: false,
        });
    }

    input
        .attrs
        .retain(|attr| !attr.meta.path().is_ident("chanchan_delegate"));
    let enum_name = format_ident!("{type_name}Message");
    let mut variants = vec![];
    let mut bound = BoundGenerics::new(&input.generics);
    let mut msg_functions = vec![];
    'items: for item in &mut input.items {
        let ImplItem::Fn(func) = item else {
            continue;
        };

        for attr in &func.attrs {
            if attr.path().is_ident("chanchan_msg") {
                if attr.meta.require_path_only().is_err() {
                    let e = Error::new_spanned(attr, "chanchan_msg doesn't take any arguments");
                    match &mut errors {
                        Some(existing) => existing.combine(e),
                        None => errors = Some(e),
                    }
                    continue;
                }
                if let Some(FnArg::Typed(_)) | None = func.sig.inputs.first() {
                    let e = Error::new_spanned(
                        &func.sig.inputs,
                        "chanchan_msg needs something like self to be the first arg.",
                    );
                    match &mut errors {
                        Some(existing) => existing.combine(e),
                        None => errors = Some(e),
                    }
                    continue 'items;
                }
                bound.visit_impl_item_fn(func);
                msg_functions.push(func);
                break;
            }
        }
    }

    let bound_generics = bound.to_bound_generics();
    let (_, bound_ty_generics, _) = bound_generics.split_for_impl();

    let ctx = DelegateCtx {
        enum_name: &enum_name,
        oneshot_ty_path: &oneshot_ty_path,
        bound_ty_generics: &bound_ty_generics,
        crate_path: &crate_path,
    };
    
    let mut match_arms = vec![];
    let mut asyncness = quote! {};

    for func in msg_functions {
        func.attrs.retain(|a| !a.path().is_ident("chanchan_msg"));
        let func_name = &func.sig.ident;
        let msg_name = format_ident!("{}", func_name.to_string().to_upper_camel_case());
        let args: Vec<_> = func
            .sig
            .inputs
            .iter()
            .filter_map(|arg| {
                let FnArg::Typed(typed) = arg else {
                    return None;
                };
                Some(typed)
            })
            .collect();
        let enum_args = args.iter().map(|arg| &arg.ty);
        let delegate_args: Vec<_> = args
            .iter()
            .enumerate()
            .map(|(idx, arg)| {
                let name = format_ident!("arg_{idx}");
                let ty = &arg.ty;
                quote! {
                    #name: #ty
                }
            })
            .collect();
        let send_args: Vec<_> = (0..args.len())
            .map(|idx| format_ident!("arg_{idx}"))
            .collect();
        let return_type = match &func.sig.output {
            ReturnType::Default => parse_quote!(()),
            ReturnType::Type(_, ty) => ty.clone(),
        };
        variants.push(quote! {
            #msg_name (
                #oneshot_ty_path<#return_type>,
                #(#enum_args),*
            )
        });

        let msg = MsgInfo {
            func,
            return_type: &return_type,
            msg_name: &msg_name,
            delegate_args: &delegate_args,
            send_args: &send_args,
        };
        for delegate in &mut delegate_types {
            delegate.add_func(&ctx, &msg);
        }

        let dot_await = if let Some(async_) = func.sig.asyncness {
            asyncness = async_.to_token_stream();
            quote! { .await }
        } else {
            quote! {}
        };

        let oneshot_type = quote! {#oneshot_ty_path<#return_type>};
        match_arms.push(quote! {
            #enum_name::#msg_name(chanchan_tx, #( #send_args ),*) => {
                <#oneshot_type as #crate_path::channels::OneshotSender::<#return_type>>::send_sync(chanchan_tx, self.#func_name(#( #send_args ),*) #dot_await)
                    .expect("chanchan: receiver dropped before return value sent — this is our bug")
            }
        });
    }

    input.items.push(
        parse_quote! {
            pub #asyncness fn chanchan_process_message(&mut self, message: #enum_name #bound_ty_generics) {
                match message {
                    #(#match_arms,)*
                }
            }
        }
    );

    let delegates = delegate_types
        .iter()
        .map(|delegate| delegate.generate(&enum_name, &bound_generics));

    if let Some(e) = errors {
        return e.into_compile_error().into();
    }

    quote! {
        #input

        enum #enum_name #bound_generics {
            #(#variants),*
        }

        #(#delegates)*
    }
    .into()
}
