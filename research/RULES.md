# Rozette Rules

Rozette is a Rust-like language that transpiles to Luau for Roblox.

**Write it like Rust.** This file lists only the differences. If Luau can't do something the way Rust does and it isn't covered here, it is a compile error.

The generated Luau is described in [COMPILER.md](COMPILER.md).

## Contents

- [Types](#types)
- [Numbers](#numbers)
- [Strings and macros](#strings-and-macros)
- [Indexing](#indexing)
- [Option and Result](#option-and-result)
- [Structs](#structs)
- [Enums and patterns](#enums-and-patterns)
- [Traits and generics](#traits-and-generics)
- [References: &T and &mut T](#references-t-and-mut-t)
- [Closures and sorting](#closures-and-sorting)
- [Iterators and HashMap](#iterators-and-hashmap)
- [Modules and `use`](#modules-and-use)
- [Roblox](#roblox)
- [Not in Rozette](#not-in-rozette)

## Types

Writing the Rust name is an error that names the right type.

| Rust | Rozette | Luau |
|---|---|---|
| `i8`–`i128`, `u8`–`u128`, `f16`–`f128`, `isize`, `usize` | `number` | `number` |
| `String`, `&str` | `str` | `string` |
| `Vec<T>`, arrays | `[T]` | `{ T }` |
| `fn`, `Fn`, `FnMut`, `FnOnce` | `fn(params) -> return_type` | function |
| `(A, B)` | `(A, B)`, read with `.1` and `.2` | `{ _1: A, _2: B }` |
| `struct MyErr(str)` | same | `{ _1: string }` |
| `Option<T>` | same | `T?` |
| `Result<T, E>` | same | `{ _tag: "Ok", _value: T }` or `{ _tag: "Err", _value: E }` |

These do not exist:

- `Box`, `Rc`, `Arc`, `RefCell` and raw pointers.
- `char`. Write a `str`.
- `Mutex`. Between Actors, use `SharedTable::update(shared, key, fn)`.
- The borrow checker and ownership. See [Structs](#structs).

## Numbers

| Rozette | Result |
|---|---|
| `7 / 2` | 3.5. `/` always keeps the decimals, like Rust floats |
| `(7 / 2).trunc()` | 3. Use it for whole-number division and float to integer |
| `-7 % 3` | -1, like Rust |
| `(-7).lua_mod(3)` | 2, Luau's own `%` |
| `n.as_u32()`, `n.as_i64()`, ... | Drops the decimals, then wraps: `3.9` gives 3, `-1` as u32 gives 4294967295 |
| `n.as_f32()`, `n.as_f16()` | Keeps the decimals and rounds to that precision. Too big becomes infinity |

`as_i64` and `as_u64` are exact only up to 2^53.

`for i in 1..5` works with whole numbers only.

## Strings and macros

There are no macros yet. The common ones are plain functions:

| Rust | Rozette |
|---|---|
| `println!("Hi")` | `print("Hi")` |
| `panic!("Oops")` | `panic("Oops")` |
| `format!("Hello {name}!")` | `` `Hello {name}!` `` |
| `format!("{agent:?}")` | `` `{agent:?}` `` |
| `assert!(a)`, `assert_eq!(a, b)` | `assert(a)`, `assert_eq(a, b)` |

`.len()` on a `str` counts bytes, like Rust.

## Indexing

Lists, tuples and slices start at **1**.

```rust
let list: [str] = ["Sword", "Shield", "Potion"];
let reward: (str, number) = ("Gems", 25);

list[1];                             // "Sword". Stops with an error outside the list
list.get(1);                         // Option, None outside the list
reward.1;                            // "Gems"
list.first().unwrap();               // first() and last() return an Option
list.last().unwrap();
list.wrapped(i + 1);                 // goes around at both ends, math goes inside
list.choose();                       // random item, an Option
for item in list {}                  // every item
for (i, item) in list.enumerate() {} // i starts at 1 (Rust starts at 0)
for i in 1..=list.len() {}           // index only
```

`wrapped()` stops with an error on an empty list.

| Wrong | Why | Write |
|---|---|---|
| `list[0]`, `tuple.0` | Error: indexes start at 1 | `list[1]`, `tuple.1` |
| `reward.3` | Error: this tuple only has `.1` and `.2` | `reward.2` |
| `0..list.len()` or `1..list.len()` to index `list` | Error: misses the last item | `for item in list` or `1..=list.len()` |
| `list[list.len() - 1]` | Warning: this is the second-to-last item | `list.last()` |
| `list[i % list.len()]` | Gives 0 when `i` is a multiple of the length | `list.wrapped(i)` |

Writing outside a list (`list[10] = x` on 3 items) compiles and leaves a gap, and so does `insert()`. Rust stops with an error in both. `remove()` gives an `Option`, which is `None` outside the list.

Changing a list while a `for` loops over it compiles for now, but items can be skipped.

## Option and Result

`Option`, `Result`, `?`, `.ok()` and `.unwrap_or()` work like in Rust, with two limits:

- `Option<Option<T>>` is allowed. Three or more levels is an error, and so are two levels inside a list or map: `[Option<Option<T>>]`.
- Anything that can hold `Some(None)`, such as `[Option<T>]`, can't go where Roblox copies tables: remotes, bindables and other Actors. That is an error.

`None` items in a list or map are real items, like in Rust:

```rust
let slots: [Option<str>] = [Some("Sword"), None, Some("Potion")];
slots.len();   // 3
slots[2];      // None
slots.first(); // Some(Some("Sword"))
slots.get(2);  // Some(None): the item exists and is None
slots.get(9);  // None: no such item
```

`.get()` on a `HashMap<K, Option<V>>` tells a missing key from a `None` value the same way.

`?` works like in Rust. When the two error types differ, it converts with `From`, and it is an error if there is no such `impl From`.

`pcall(|| ...)` runs a function and catches a panic. It gives a `Result<T, str>`, with the message in `Err`. The message starts with the script and line, such as `Shop:12: No prices`:

```rust
match pcall(|| store.get_async("coins")) {
    Ok(coins) => print(coins),
    Err(message) => print(`Failed: {message}`),
}
```

## Structs

There is no ownership, so a value is never moved and stays usable.

| | Without `Copy` | With `#[derive(Clone, Copy)]` |
|---|---|---|
| `let b = a`, or passing `a` | Both names are the same struct | Copied |
| Passing `&` or `&mut`, changing a field | Never copies | Never copies |

- A tuple is copied like a `Copy` struct when everything in it can be copied: `number`, `str`, `bool`, `fn`, `Copy` structs and other such tuples. Otherwise it is shared. Enums with data follow the same rules as structs.
- `.clone()` makes a separate struct, including the structs and lists inside it. It needs `#[derive(Clone)]`. `Copy` needs `Clone` next to it, like in Rust.
- `Copy` on a struct with a list or map is an error, also when it is inside a tuple.
- `let mut b = a` is an error when both would be the same struct, list or map and `a` is not `mut`, because changing `b` would change `a`. The same goes for passing `a` to a `mut` parameter, such as `fn hurt(mut agent: Agent)`.
- `print(a)` and `` `{a:?}` `` work on every struct, without `derive(Debug)`.
- `==` compares every field and needs `Eq`. Without `Eq` it is an error. `PartialEq` means exactly the same as `Eq`.
- `a.ref_eq(b)` checks whether both are the same struct in memory.
- The derives are `Eq` (or `PartialEq`), `Clone` and `Copy`. Others, such as `Default` and `PartialOrd`, are an error for now, and so are `<` and `>` on structs.
- Fields are private to their file unless they are `pub`, like in Rust.

## Enums and patterns

Enums, `match`, `if let`, `let...else` and `while let` work like in Rust, and so do all patterns, except `ref` and `&`, which are about borrowing.

## Traits and generics

- Traits, generics, associated types and operator traits (`Add`, `Mul`, ...) work like in Rust. `Add` and `HashMap` don't need a `use`.
- `fn inspect(item: impl Usable + Describe)` takes any type with both traits, like in Rust. The compiler knows the exact type at every call. In a `let` or a struct field, `impl` is an error.
- `dyn Usable` is for values of different types together, such as a list with potions and torches: `[dyn Usable]`. It works without `Box` or `&`, and on every type, also `number`. For a parameter, use `impl`.
- `dyn` takes one trait, so `dyn A + B` is an error. The trait can have type parameters: `[dyn Convert<str>]`. Operator traits and `From` can't be `dyn`, like in Rust. A function that takes `self` is fine.
- A struct with `Copy` is copied when it becomes `dyn`. Any other struct stays the same one.
- An item of a `[dyn Usable]` can be passed to an `impl Usable` parameter. Rust needs `?Sized` for that.
- When two traits have a function with the same name, say which one: `Label::describe(&bow)`.
- `for` never copies the items. So `for mut item in list` changes the items in the list, also with `Copy`. Rust needs `iter_mut()`. With `number`, `str`, `bool` and other plain values it is an error: write `list[i] = ...`.

## References: &T and &mut T

References are for structs, lists, maps, tuples and enums. The types `&str`, `&bool`, `&number`, `&Option` and `&fn` are an error, also with `&mut`. Return the new value instead.

```rust
fn work(n: &mut number) {}
//         ^^^^ Error: builtin types cannot be referenced.
//            | See: RULES.md#references-t-and-mut-t

fn work(n: number) -> number { n + 1 }              // return the new value
fn heal(agent: &mut Agent) { agent.health = 100; }  // fine, Agent is a struct
```

Traits work on those types too, with two rules:

- A trait can take `&self` on them, and `inspect(&5)` works when the parameter is `&impl Usable` or `&T`. The compiler knows the type there, and the `&` does nothing.
- `&mut self` is an error on them, and on an enum without data. The change would be lost, because Luau passes these by value.

`*target = Agent { name: "Ellen", health: 100 };` works on a `&mut Agent`. `get_mut()` does not exist for now.

`let first = &mut a;` is allowed. It means `let mut first = a;`, but never copies, also with `Copy`.

## Closures and sorting

- `move` copies captured `number`, `str`, `bool` and `Copy` structs. Everything else stays shared.
- A closure that changes a variable around it needs `let mut`, like in Rust: `let mut add = |n: number| coins += n;`. This includes changing a table from outside, and closures that a function returns.
- `.sort()`, `.sort_by()` and `.sort_by_key()` keep equal items in order, like Rust. `.lua_sort()` is faster, but equal items can change order.

## Iterators and HashMap

- Iterators work like in Rust and need `.iter()`. Only `list.enumerate()` works directly.
- Closures get the item itself, never a reference: `.filter(|price| price < 30)`, without `*`.
- An iterator can't be kept in a variable for now.
- Anything except an `Option` can be a `HashMap` key. `str`, `number`, `bool` and enums without data are found by value. Structs, lists, tuples, other enums and closures are found only by the same one in memory, so a copy is a different key.
- There is no `entry()`. Write `coins.update("Bob", 0, |n| n + 5)`: the key, the value to start from, and the change.

## Modules and `use`

`crate` is the whole game, and the service comes first. Names are written in snake_case.

```rust
// MyScript, in ReplicatedStorage
pub struct Agent { pub name: str, pub health: number }
pub const MAX_HEALTH: number = 100;
pub fn heal(agent: &mut Agent) {
    agent.health = MAX_HEALTH;
}

// Another script
use crate::replicated_storage::my_script::{Agent, heal};
```

| Path | Module | Luau |
|---|---|---|
| `crate::replicated_storage::my_script` | From the top of the game | `require("@game/ReplicatedStorage/MyScript")` |
| `super::my_script` | Next to this one | `require("./MyScript")` |
| `super::super::my_script` | One level up | `require("../MyScript")` |
| `self::my_script` | Inside this one | `require("@self/MyScript")` |

- `use` follows Rust's file hierarchy. `require` follows Luau's rules and is not actively checked.
- The file name says what a file becomes, like in Rojo:

| File | Becomes |
|---|---|
| `my_script.roze` | ModuleScript |
| `my_script.server.roze` | Script |
| `my_script.client.roze` | LocalScript |
| `item_shop/mod.roze` or `item_shop/lib.roze` | The ModuleScript `item_shop`, with the other files of the folder inside it |

- There are no Folder instances. A folder without `mod.roze` or `lib.roze` is an error, except the folder of a service.
- `use a::{b, c}`, `use a::*`, `use a::b as c` and `pub use` work like in Rust. `mod` is not needed.
- `my_script` finds `MyScript`, `myScript` or `my_script`. Error: none or several match.
- A Luau module that returns one value: `use crate::replicated_storage::my_script::default_value as increment_counter;`. If the returned function or variable has a name, that name works in place of `default_value`.
- In `StarterGui`, `StarterPack` and `StarterPlayer`, use `self::` and `super::`. Scripts there run as copies, so `crate::` would load a different copy of the module.
- A module runs once, the first time it is loaded. The server, each client and each Actor load their own copy and don't share its state.
- On the client, `use` does not wait for a module that hasn't loaded yet.

Errors:

- Using an item, field or function that isn't `pub` in another file.
- A `pub` value that is `mut`. `use` copies numbers, strings and bools, so later changes would be lost. Use a function that returns the value.
- Two modules that `use` each other.
- `use` on a Script or LocalScript.
- Client code that uses `ServerStorage` or `ServerScriptService`.

## Roblox

```rust
let players = game.get_service("Players");
let mut part = Instance::new("Part", None);
part.parent = workspace;
part.touched.connect(|hit| print(hit.name));
task::wait(1);
```

- Roblox names are snake_case. Declarations say which Luau name each one becomes, and its types. They are normal `.roze` files with `#[bridge(...)]`:

```rust
impl Instance for Part {
    #[bridge(paste_name = "WaitForChild")]
    fn wait_for_child(&self, name: str, time_limit: Option<number>) -> Option<dyn Instance>;
}
```

- Globals are declared as a `const` without a value, properties as fields, and events as fields with the type `Event<fn(...)>`:

```rust
#[bridge(paste_name = "workspace")]
pub const workspace: Workspace;

pub struct Part {
    #[bridge(paste_name = "Anchored")]
    pub anchored: bool,
    #[bridge(paste_name = "Touched")]
    pub touched: Event<fn(Part)>,
}
```

- A declaration can work out its return type while compiling, with `-> const { ... }`. So `game.get_service("Players")` gives a `Players`, and a name that doesn't exist is a compile error:

```rust
impl DataModel {
    #[bridge(paste_name = "GetService")]
    pub fn get_service(&self, name: str) -> const {
        match name {
            "Players" => Players,
            "Workspace" => Workspace,
            _ => panic(`{name} is not a service`),
        }
    };
}
```

- This needs a literal or a `const`. With any other value the type is `luau_any`.
- `luau_any` is a value from Luau whose type isn't known. Fields and functions work without a declaration, and their names go into the Luau exactly as you write them. Give it a type to get normal Rozette again, which is not checked:

```rust
let service = game.get_service(name);           // luau_any, name is a variable
service.GetPlayers();                           // service:GetPlayers()
let players: Players = game.get_service(name);  // from here on a Players
```

- `Instance` is a trait that every Roblox class has. `fn destroy(item: impl Instance)` takes a `Part` or a `Folder`, and a function that gives any kind of instance returns a `dyn Instance`.
- Luau's metatables are traits too: `Index` for reading a field, `NewIndex` for assigning one and `Call` for calling a value. They say what a declaration allows, and only declarations can use them for now:

```rust
impl<T: Instance> NewIndex<"parent", T> for Part {}

part.parent = folder; // fine, Folder has the trait Instance
part.parent = 5;      // error: number doesn't have the trait Instance
```

- A Luau function that returns several values gives a tuple: `let (player, message) = event.wait();`.
- `::` for libraries and types (`task::wait`, `Instance::new`, `SharedTable::update`), `.` for values (`part.touched`, `workspace.find_first_child`).
- Setting a property needs `let mut`.
- A Roblox function that can return nil gives an `Option`.
- Every argument has to be written. Write `None` for one you want to leave out.
- RemoteEvents take any parameters, like in Luau. A `dyn` value is an error there, and also in other remotes, bindables and between Actors, because Roblox copies the table without its metatable.
- Reading a `SharedTable` gives an `Option`, because the key may not exist.
- There is no `async` or `await`. A function that waits, such as `task::wait(1)`, pauses the script by itself.

## Not in Rozette

| Rust | Error |
|---|---|
| `async fn` | async doesn't exist, write a normal `fn` |
| `.await` | await doesn't exist, call the function and it waits by itself |
| `std::thread` | threads don't exist, write `task::spawn(...)`, or `task::wait(1)` for `thread::sleep` |
| `unsafe`, `*const T` | unsafe and raw pointers don't exist |
| `#[test]`, `#[cfg(test)]`, `#[should_panic]` | tests don't exist for now |
| `&'a T` | lifetimes don't exist, remove `'a`. Loop labels such as `'search:` are fine |
