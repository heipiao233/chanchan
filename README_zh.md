# chanchan

[English](https://github.com/heipiao233/chanchan/blob/main/README.md) | **简体中文**

[![crates.io](https://img.shields.io/crates/v/chanchan.svg)](https://crates.io/crates/chanchan)
[![docs.rs](https://docs.rs/chanchan/badge.svg)](https://docs.rs/chanchan)
[![CI](https://github.com/heipiao233/chanchan/actions/workflows/ci.yaml/badge.svg?branch=main)](https://github.com/heipiao233/chanchan/actions/workflows/ci.yaml)
[![MSRV](https://img.shields.io/crates/msrv/chanchan)](#)
[![License](https://img.shields.io/crates/l/chanchan.svg)](https://github.com/heipiao233/chanchan/blob/main/LICENSE-MIT)

> **告别跨线程方法调用的消息地狱，比 actor 框架更轻。**

`chanchan` 让你可以像调用普通方法一样，从其他线程调用某个对象上的方法。你无需为每个操作手写消息枚举、`match` 分支、通道发送和 `oneshot` 回复，只需给固有 `impl` 块加上属性，然后调用生成的委托。

它**不是** actor 框架，但可用于实现一个 actor 模型。`chanchan` 不提供运行时，不运行消息循环。通道的选择、对象的所有权、如何从 `mpsc` 通道读取消息完全由你。这提供了更高的自由度，例如与 `calloop` 这样的事件循环同时使用。

## 特性

- `#[chanchan_msg]` 把方法变成请求/响应消息。
- 生成消息枚举、一个或多个委托结构体，以及消息处理方法。
- 支持同步和异步消息方法。
- 基于 trait 的通道抽象。
- 关闭默认的 `std` 特性并提供自己的通道实现后，可用于 `no_std`。
- 不提供运行时；接收消息的循环可以放在你自己的线程、事件循环或异步运行时中。

## 安装

```
cargo add chanchan
```

## 快速开始

```rust
use std::sync::mpsc;
use std::thread;

use chanchan::chanchan;

struct Counter {
    num: usize,
}

#[chanchan]
impl Counter {
    #[chanchan_msg]
    fn add(&mut self, value: usize) -> usize {
        self.num += value;
        self.num
    }
}

fn main() {
    let mut counter = Counter { num: 0 };
    let (tx, rx) = mpsc::channel();
    let delegate = CounterDelegate::new(tx);

    let worker = thread::spawn(move || {
        delegate.add(2).unwrap();
        delegate.add(3).unwrap();
    });

    for message in rx {
        let _ = counter.chanchan_process_message(message);
    }
    worker.join().unwrap();

    assert_eq!(counter.num, 5);
    println!("{}", counter.num);
}
```

输出：

```text
5
```

宏生成了 `CounterMessage`、`CounterDelegate` 和 `Counter::chanchan_process_message`。

## 工作原理

```text
调用方线程                                      持有对象的线程
─────────                                       ────────────
delegate.add(2)  ── CounterMessage::Add ──▶ mpsc ──▶ rx 循环
   ▲                                                     │
   │                                        counter.chanchan_process_message(message)
   │                                                     │
   └──────────── oneshot 返回值 ◀────────────────────────┘
                                                     self.add(2)
```

1. 委托为返回值创建一个 `oneshot` 通道，并通过 `mpsc` 通道发送一条消息，消息中包含 oneshot 发送端和调用参数。
2. 持有对象的线程接收消息并调用 `chanchan_process_message`。
3. 生成的 `match` 在 `self` 上调用真正的方法，并通过 `oneshot` 通道把返回值发回。
4. 委托收到结果并返回 `Result<ReturnType, ChanchanDelegateError>`。持有对象的线程一次只处理一条消息。

## 示例

`chanchan` crate 包含以下可运行的示例：

| 示例 | 演示内容 | 命令 |
| --- | --- | --- |
| `simple` | 使用 `std::sync::mpsc` 和默认委托。 | `cargo run -p chanchan --example simple` |
| `with_generic` | 同 `simple`，但展示泛型支持。 | `cargo run -p chanchan --example with_generic` |
| `with_tokio` | 使用 Tokio mpsc/oneshot 通道和异步委托（`async_callee = true`）。 | `cargo run -p chanchan --example with_tokio --features tokio` |
| `multi_delegate` | 两个异步模式不同、共享同一通道的委托。 | `cargo run -p chanchan --example multi_delegate --features tokio` |
| `with_calloop` | 使用 calloop mpsc 通道，并用 EventLoop 处理消息。 | `cargo run -p chanchan --example with_calloop --features calloop` |

## 开发

```bash
git clone git@github.com:heipiao233/chanchan.git
cd chanchan
cargo test --all-features
```

## 限制与说明

- 仅支持固有 `impl` 块；不支持为 trait 实现生成委托。
- 每个 `#[chanchan_msg]` 方法的第一个参数必须是接收者。
- 委托调用会阻塞（或等待）直到消息被处理。通道发送错误会作为 `Err` 返回。
- 消息接收由用户手动进行。
- 禁止在同一个类型上的两个 `impl` 上同时使用 chanchan，但我们无法检测。
