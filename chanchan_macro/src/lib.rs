use heck::ToUpperCamelCase;
use proc_macro::TokenStream;
use proc_macro_crate::{FoundCrate, crate_name};
use proc_macro2::Span;
use quote::{ToTokens, format_ident, quote};
use syn::{
    Error, FnArg, Generics, Ident, ImplItem, ImplItemFn, LitBool, Path, ReturnType, Token, Type,
    TypeGenerics, Visibility, meta::ParseNestedMeta, parse_macro_input, parse_quote, visit::Visit,
};
use synbounds::BoundGenerics;

struct ChanchanDelegate {
    name: Ident,
    mpsc_ty: Path,
    delegate_funcs: Vec<proc_macro2::TokenStream>,
    async_callee: bool,
    vis: Visibility,
    #[cfg(not(feature = "std_enabled"))]
    using_default_mpsc: bool,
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
        let vis = &self.vis;
        quote! {
            #vis struct #delegate_name #bound_generics {
                channel: #sender_type <#enum_name #bound_ty_generics>
            }

            impl #bound_impl_generics ::core::clone::Clone for #delegate_name #bound_ty_generics #bound_where_clause {
                fn clone(&self) -> Self {
                    Self {
                        channel: self.channel.clone()
                    }
                }
            }

            impl #bound_impl_generics #delegate_name #bound_ty_generics #bound_where_clause {
                #(#delegate_funcs)*

                pub fn new(channel: #sender_type <#enum_name #bound_ty_generics>) -> Self {
                    Self {
                        channel
                    }
                }
            }
        }
    }

    fn add_func(&mut self, ctx: &DelegateCtx<'_, '_>, msg: &MsgInfo<'_>) {
        let DelegateCtx {
            enum_name,
            oneshot_ty_path,
            bound_ty_generics,
            crate_path,
        } = *ctx;
        let MsgInfo {
            func,
            return_type,
            msg_name,
            delegate_args,
            send_args,
        } = *msg;

        let sender_type = &self.mpsc_ty;
        let func_name = &func.sig.ident;
        let oneshot_type = quote! { #oneshot_ty_path<#return_type> };

        if self.async_callee {
            let mpsc_sender_type = quote! {
                <#sender_type <#enum_name #bound_ty_generics> as #crate_path::channels::AsyncMpscSender::<#enum_name #bound_ty_generics>>
            };
            let oneshot_sender_type = quote! {
                <#oneshot_type as #crate_path::channels::AsyncOneshotSender::<#return_type>>
            };
            let oneshot_receiver_type = quote! {
                <#oneshot_sender_type::ReceiverAsync as #crate_path::channels::OneshotReceiver::<#return_type>>
            };
            self.delegate_funcs.push(quote! {
                pub async fn #func_name(&self, #( #delegate_args ),*) -> ::core::result::Result<#return_type, #crate_path::error::ChanchanDelegateError<#mpsc_sender_type::ErrorAsync, #oneshot_receiver_type::Error>> {
                    let (tx, rx) = <#oneshot_type as #crate_path::channels::OneshotSender::<#return_type>>::create();
                    #mpsc_sender_type::send_async(&self.channel, #enum_name::#msg_name(tx, #( #send_args ),*)).await
                        .map_err(|e| #crate_path::error::ChanchanDelegateError::SendError(e))?;
                    #oneshot_receiver_type::recv_async(rx).await
                        .map_err(|e| #crate_path::error::ChanchanDelegateError::RecvError(e))
                }
            });
        } else {
            let mpsc_sender_type = quote! {
                <#sender_type <#enum_name #bound_ty_generics> as #crate_path::channels::MpscSender::<#enum_name #bound_ty_generics>>
            };
            let oneshot_sender_type = quote! {
                <#oneshot_type as #crate_path::channels::OneshotSender::<#return_type>>
            };
            let oneshot_receiver_type = quote! {
                <#oneshot_sender_type::Receiver as #crate_path::channels::SyncOneshotReceiver::<#return_type>>
            };
            self.delegate_funcs.push(quote! {
                pub fn #func_name (&self, #( #delegate_args ),*) -> ::core::result::Result<#return_type, #crate_path::error::ChanchanDelegateError<#mpsc_sender_type::Error, #oneshot_receiver_type::ErrorSync>> {
                    let (tx, rx) = #oneshot_sender_type::create();
                    #mpsc_sender_type::send_sync(&self.channel, #enum_name::#msg_name(tx, #( #send_args ),*))
                        .map_err(|e| #crate_path::error::ChanchanDelegateError::SendError(e))?;
                    #oneshot_receiver_type::recv_sync(rx)
                        .map_err(|e| #crate_path::error::ChanchanDelegateError::RecvError(e))
                }
            });
        }
    }

    fn parse(&mut self, meta: &ParseNestedMeta) -> syn::Result<()> {
        if meta.path.is_ident("mpsc") {
            meta.input.parse::<Token![=]>()?;
            self.mpsc_ty = meta.input.parse()?;
            #[cfg(not(feature = "std_enabled"))]
            {
                self.using_default_mpsc = false;
            }
            return Ok(());
        } else if meta.path.is_ident("async_callee") {
            meta.input.parse::<Token![=]>()?;
            self.async_callee = meta.input.parse::<LitBool>()?.value;
            return Ok(());
        } else if meta.path.is_ident("visibility") {
            meta.input.parse::<Token![=]>()?;
            self.vis = meta.input.parse()?;
            return Ok(());
        } else if let Ok(ident) = meta.path.require_ident() {
            self.name = ident.clone();
            return Ok(());
        }
        Err(meta.error("unrecognized chanchan_delegate"))
    }

    fn new(type_name: &Ident) -> Self {
        ChanchanDelegate {
            name: format_ident!("{type_name}Delegate"),
            mpsc_ty: parse_quote!(::std::sync::mpsc::Sender),
            delegate_funcs: vec![],
            async_callee: false,
            vis: parse_quote!(pub),
            #[cfg(not(feature = "std_enabled"))]
            using_default_mpsc: true,
        }
    }
}

fn get_crate_path() -> proc_macro2::TokenStream {
    const PKG: &str = "chanchan";
    let pkg_ident = PKG.replace('-', "_");

    let in_doctest = std::env::var_os("UNSTABLE_RUSTDOC_TEST_PATH").is_some();
    let is_bin = std::env::var_os("CARGO_BIN_NAME").is_some();
    let cur_crate = std::env::var("CARGO_CRATE_NAME").ok();

    let is_own_lib = !in_doctest && !is_bin && cur_crate.as_deref() == Some(pkg_ident.as_str());

    if is_own_lib {
        return quote!(crate);
    }

    match crate_name(PKG) {
        Ok(FoundCrate::Name(name)) => {
            let id = Ident::new(&name, Span::call_site());
            quote!(::#id)
        }
        _ => {
            let id = Ident::new(&pkg_ident, Span::call_site());
            quote!(::#id)
        }
    }
}

fn chanchan_impl(
    crate_path: proc_macro2::TokenStream,
    oneshot_ty_path: Path,
    async_oneshot_sender: bool,
    message_vis: Visibility,
    mut input: syn::ItemImpl,
) -> syn::Result<proc_macro2::TokenStream> {
    let Some(type_name) = (match &*input.self_ty {
        Type::Path(type_path) => type_path.path.segments.last().map(|s| s.ident.clone()),
        _ => None,
    }) else {
        return Err(Error::new_spanned(
            input.self_ty,
            "chanchan can't handle this type name",
        ));
    };
    if let Some(trait_) = input.trait_ {
        return Err(Error::new_spanned(
            trait_.0,
            "chanchan doesn't support trait impl",
        ));
    }

    if let Some(attr) = input
        .attrs
        .iter()
        .find(|attr| attr.meta.path().is_ident("chanchan"))
    {
        return Err(Error::new_spanned(attr, "two `chanchan`s is not supported"));
    }
    let mut delegate_types: Vec<_> = input
        .attrs
        .iter()
        .filter(|attr| attr.meta.path().is_ident("chanchan_delegate"))
        .map(|attr| {
            let mut delegate = ChanchanDelegate::new(&type_name);
            attr.parse_nested_meta(|meta| delegate.parse(&meta))?;
            #[cfg(not(feature = "std_enabled"))]
            if delegate.using_default_mpsc {
                return Err(Error::new_spanned(
                    attr,
                    "no `mpsc` implementation provided, and the `std` feature of chanchan is disabled",
                ));
            }
            Ok::<_, syn::Error>(delegate)
        })
        .collect::<Result<_, _>>()?;

    if delegate_types.is_empty() {
        #[cfg(not(feature = "std_enabled"))]
        return Err(Error::new(
            Span::call_site(),
            "the `std` feature of chanchan is disabled, thus the default delegate is unavailable",
        ));
        #[cfg(feature = "std_enabled")]
        delegate_types.push(ChanchanDelegate::new(&type_name));
    }

    input
        .attrs
        .retain(|attr| !attr.meta.path().is_ident("chanchan_delegate"));
    let enum_name = format_ident!("{type_name}Message");
    let mut variants = vec![];
    let mut bound = BoundGenerics::new(&input.generics);
    let mut msg_functions = vec![];
    for item in &mut input.items {
        let ImplItem::Fn(func) = item else {
            continue;
        };

        for attr in &func.attrs {
            if attr.path().is_ident("chanchan_msg") {
                if attr.meta.require_path_only().is_err() {
                    return Err(Error::new_spanned(
                        attr,
                        "chanchan_msg doesn't take any arguments",
                    ));
                }
                if let Some(FnArg::Typed(_)) | None = func.sig.inputs.first() {
                    return Err(Error::new_spanned(
                        &func.sig.inputs,
                        "chanchan_msg needs something like self to be the first arg.",
                    ));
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
    let mut asyncness = if async_oneshot_sender {
        quote! { async }
    } else {
        quote! {}
    };

    for func in msg_functions {
        func.attrs.retain(|a| !a.path().is_ident("chanchan_msg"));

        if !func.sig.generics.params.is_empty() {
            return Err(Error::new_spanned(
                &func.sig.generics,
                "generic is unsupported in `chanchan_msg`.",
            ));
        }

        if let Some(input) = func.sig.inputs.iter().find(|input| match input {
            FnArg::Typed(typed) => {
                matches!(*typed.ty, Type::Reference(_))
            }
            _ => false,
        }) {
            return Err(Error::new_spanned(
                input,
                "reference arguments is unsupported in `chanchan_msg`.",
            ));
        }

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
        if async_oneshot_sender {
            match_arms.push(quote! {
                #enum_name::#msg_name(chanchan_tx, #( #send_args ),*) => {
                    <#oneshot_type as #crate_path::channels::AsyncOneshotSender::<#return_type>>::send_async(chanchan_tx, self.#func_name(#( #send_args ),*) #dot_await).await
                        .map_err(|e| #crate_path::error::ChanchanProcessError::ReplyDropped)
                }
            });
        } else {
            match_arms.push(quote! {
                #enum_name::#msg_name(chanchan_tx, #( #send_args ),*) => {
                    <#oneshot_type as #crate_path::channels::OneshotSender::<#return_type>>::send_sync(chanchan_tx, self.#func_name(#( #send_args ),*) #dot_await)
                        .map_err(|e| #crate_path::error::ChanchanProcessError::ReplyDropped)
                }
            });
        }
    }

    input.items.push(
        parse_quote! {
            pub #asyncness fn chanchan_process_message(&mut self, message: #enum_name #bound_ty_generics) -> ::core::result::Result<(), #crate_path::error::ChanchanProcessError> {
                match message {
                    #(#match_arms,)*
                }
            }
        }
    );

    let delegates = delegate_types
        .iter()
        .map(|delegate| delegate.generate(&enum_name, &bound_generics));

    Ok(quote! {
        #input

        #message_vis enum #enum_name #bound_generics {
            #(#variants),*
        }

        #(#delegates)*
    })
}

#[proc_macro_attribute]
pub fn chanchan(attr: TokenStream, item: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(item as syn::ItemImpl);
    let crate_path = get_crate_path();
    let mut oneshot_ty_path = parse_quote!(#crate_path::oneshot::Sender);
    let mut async_oneshot_sender = false;
    let mut message_vis: Visibility = parse_quote!(pub);

    #[cfg(not(feature = "oneshot_enabled"))]
    let mut default_oneshot = true;
    let parser = syn::meta::parser(|meta| {
        if meta.path.is_ident("oneshot_sender") {
            meta.input.parse::<Token![=]>()?;
            oneshot_ty_path = meta.input.parse()?;
            #[cfg(not(feature = "oneshot_enabled"))]
            {
                default_oneshot = false;
            }
            return Ok(());
        }
        if meta.path.is_ident("async_oneshot_sender") {
            meta.input.parse::<Token![=]>()?;
            async_oneshot_sender = meta.input.parse::<LitBool>()?.value;
            return Ok(());
        }
        if meta.path.is_ident("message_visibility") {
            meta.input.parse::<Token![=]>()?;
            message_vis = meta.input.parse()?;
            return Ok(());
        }
        Err(meta.error("unrecognized chanchan"))
    });
    parse_macro_input!(attr with parser);
    #[cfg(not(feature = "oneshot_enabled"))]
    if default_oneshot {
        return Error::new(
            Span::call_site(),
            "no `oneshot` implementation provided, and the `oneshot` feature of chanchan is disabled",
        ).into_compile_error().into();
    }

    chanchan_impl(
        crate_path,
        oneshot_ty_path,
        async_oneshot_sender,
        message_vis,
        input,
    )
    .unwrap_or_else(|e| e.into_compile_error())
    .into()
}
