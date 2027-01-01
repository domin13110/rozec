# Rozette Compiler Note

For the person writing the compiler. [RULES.md](RULES.md) says what the language means, this file says what to generate and what to reject.

1. [Ground rules](#1-ground-rules)
2. [Types](#2-types)
3. [Operators and numbers](#3-operators-and-numbers)
4. [The `std` library](#4-the-std-library)
5. [Option and Result](#5-option-and-result)
6. [Lists and maps](#6-lists-and-maps)
7. [Tuples and structs](#7-tuples-and-structs)
8. [Blocks, closures and sorting](#8-blocks-closures-and-sorting)
9. [Modules](#9-modules)
10. [Enums, patterns and values](#10-enums-patterns-and-values)
11. [Traits and generics](#11-traits-and-generics)
12. [Roblox and declaration files](#12-roblox-and-declaration-files)
13. [Errors and warnings](#13-errors-and-warnings)
14. [Later](#14-later)
15. [Not decided yet](#15-not-decided-yet)

## 1. Ground rules

- Anything RULES.md doesn't cover follows Rust. If Luau can't do it the same way, report a compile error. Never generate Luau that behaves differently without saying so.
- **Name collisions:** before inserting any name into the output, check that it isn't already taken. This covers every name the compiler makes up, such as `std`, `coins_copy`, `show_Sword`, the generated `Agent.eq` and `Agent.debug`, and the module table `my_script`.
- **Reserved words:** a name that is reserved in Luau (`end`, `local`, `nil`, ...) gets a `_` at the end: `end_`. The same goes for the globals that generated code uses: `error`, `assert`, `math`, `table`, `type`, `tostring`, `require`, `setmetatable` and so on. Otherwise `let error = "x";` would break every `panic` after it.
- **Order:** a function called above its definition is moved up. Two functions that call each other are declared first with `local a, b`.
- **Comments** are kept: `//` becomes `--` and `///` becomes `---`.
- The output must be valid in the newest Luau release, which is what Roblox runs. An error that only an older local Luau reports doesn't count.
- Many choices below depend on the type (`Option<T>` or `Option<Option<T>>`, `Copy` or not, `Eq` or not), so types must be known before generating code.
- There is no borrow checker and no ownership. Using a value after `let b = a` is fine.

## 2. Types

| Rozette | Luau type | Luau value |
|---|---|---|
| `number` | `number` | |
| `str` | `string` | |
| `bool` | `boolean` | |
| `[T]` | `{ T }` | `{ a, b }`, starts at 1 |
| `[Option<T>]` | `{ T }` | `None` items are `std.SOME_NONE` |
| `(A, B)` | `{ _1: A, _2: B }` | `{ _1 = a, _2 = b }` |
| `struct Agent { name: str }` | `{ name: string }` | `{ name = "Ellen" }`, a plain table without a metatable |
| `struct MyErr(str)` | `{ _1: string }` | `{ _1 = "..." }`, a table even with one field |
| `enum` with data in any variant | a union of the variants | `{ _tag = "Heal", _1 = 25 }`, `{ _tag = "Move", x = 1 }` |
| `enum` without any data | `"Common" \| "Rare"` | `"Common"` |
| `HashMap<K, V>` | `{ [K]: V }` | `{}` |
| `luau_any` | `any` | unchanged, see [luau_any](#luau_any) |
| `dyn Trait` | a table type with the trait's functions | the struct itself, with a metatable. Other types go in a small table, see [Traits and generics](#11-traits-and-generics) |
| `impl Trait` | the real type | the value itself |
| `Option<T>` | `T?` | `nil` or the value |
| `Option<Option<T>>` | `T?` | `nil`, `std.SOME_NONE` or the value |
| `Result<T, E>` | `Result<T, E>` from [`std`](#4-the-std-library) | `{ _tag = "Ok", _value = v }` or `{ _tag = "Err", _value = e }` |
| `fn(A) -> B` | `(A) -> B` | function. Covers `fn`, `Fn`, `FnMut` and `FnOnce` |
| `&T`, `&mut T` | same as `T` | the same table |

Rust type names are errors, see [Errors and warnings](#13-errors-and-warnings).

## 3. Operators and numbers

| Rozette | Luau |
|---|---|
| `a / b` | `a / b`, decimals kept: `7 / 2` is 3.5 |
| `a % b` | `math.fmod(a, b)`: `-7 % 3` is -1 |
| `a.lua_mod(b)` | `a % b`: gives 2 for -7 and 3 |
| `n.trunc()` | `std.trunc(n)`: drops the decimals, toward zero |
| `n.as_u32()`, `n.as_i64()` and the other integer types | `std.as_u32(n)`, `std.as_i64(n)`, ... Drops the decimals **first**, then wraps to that size: `3.9` gives 3, `-1` as u32 gives 4294967295 |
| `n.as_f32()`, `n.as_f16()` | `std.as_f32(n)`, `std.as_f16(n)`. Keeps the decimals and rounds to that precision. Too big becomes infinity, it doesn't wrap |
| `` `Hello {name}!` `` | `` `Hello {name}!` `` |
| `print(x)`, `panic(x)` | `print(x)`, `error(x)`. Plain functions, not macros. `error` puts the script and line in front of the message, which stays that way |
| `assert(x)`, `assert_eq(a, b)` | `assert(x)`, `assert(a == b)`, with the type's own compare function |
| `s.len()` on a `str` | `#s`, counts bytes |

`as_i64` and `as_u64` are exact only up to 2^53, because a Luau `number` is a 64-bit float.

## 4. The `std` library

Runtime functions the generated code calls. They live in `Std.luau`.

```lua
--!strict
-- Std.luau
export type Result<T, E> =
    | { _tag: "Ok", _value: T }
    | { _tag: "Err", _value: E }

local std = {}

-- Some(None). Created once, shared by the whole program.
std.SOME_NONE = table.freeze({}) :: any

-- Option<T>
function std.unwrap<T>(value: T?): T
    if value == nil then
        error("tried to unwrap a None value")
    end
    return value
end

-- Option<Option<T>>
function std.unwrap_option<T>(value: T?): T?
    if value == nil then
        error("tried to unwrap a None value")
    end
    return if value == std.SOME_NONE then nil else value
end

-- .ok() on Result<T, E>
function std.result_ok<T, E>(v: Result<T, E>): T | nil
    return if v._tag == "Err" then nil else v._value
end

-- .ok() on Result<Option<T>, E>
function std.result_ok_option<T, E>(v: Result<T?, E>): T?
    if v._tag == "Err" then
        return nil
    end
    return if v._value == nil then std.SOME_NONE else v._value
end

-- list.wrapped(i)
function std.list_wrapped<T>(list: { T }, i: number): T
    if #list == 0 then
        error("wrapped() called on an empty list")
    end
    return list[(i - 1) % #list + 1]
end

function std.trunc(n: number): number
    return if n < 0 then math.ceil(n) else math.floor(n)
end

-- One for each integer type. The signed ones also move the top half below zero.
function std.as_u8(n: number): number
    return std.trunc(n) % 256
end

-- .clone() on a value with structs, lists or maps inside.
-- table.clone keeps the metatable of a dyn, and SOME_NONE stays the same table.
function std.clone<T>(value: T): T
    if type(value) ~= "table" or value == std.SOME_NONE then
        return value
    end
    local copy: any = table.clone(value)
    for key, inner in copy do
        copy[key] = std.clone(inner)
    end
    return copy
end

-- *target = value on an enum with data. The new variant can have other fields.
function std.replace<T>(target: T & {}, value: T & {})
    if target == value then
        return
    end
    table.clear(target :: any)
    for key, inner in value :: any do
        (target :: any)[key] = inner
    end
end

-- Catches a panic
function std.pcall<T>(run: () -> T): Result<T, string>
    local ok, value = pcall(run)
    if ok then
        return { _tag = "Ok", _value = value }
    end
    return { _tag = "Err", _value = tostring(value) }
end

return std
```

**`SOME_NONE` must be the same table everywhere**, because it is recognized by identity. If each file created its own `std`, `Some(None)` from one module would not be recognized in another, with no error. Every generated file loads it with `require`, from the path in the build configuration.

## 5. Option and Result

```rust
struct MyErr(str);

fn get_msg1() -> Result<str, MyErr> {
    Err(MyErr("doesn't work.."))
}

fn get_msg2() -> Option<str> {
    None
}

fn work() -> Option<(str, str)> {
    let msg1 = get_msg1().ok()?;
    let msg2 = get_msg2().unwrap_or("...");
    Some((msg1, msg2))
}
```
Becomes:
```lua
type MyErr = { _1: string }

local function get_msg1(): Result<string, MyErr>
    return { _tag = "Err", _value = { _1 = "doesn't work.." } }
end

local function get_msg2(): string | nil
    return nil
end

local function work(): { _1: string, _2: string } | nil
    local msg1 = std.result_ok(get_msg1())
    if msg1 == nil then
        return nil
    end
    local msg2 = get_msg2()
    msg2 = if msg2 == nil then "..." else msg2
    return { _1 = msg1, _2 = msg2 }
end
```

Always compare with `== nil`. `x or default` and `if x then` are wrong for `Option<bool>`, because `Some(false)` would count as `None`.

### `?` and `unwrap_or` on a Result

| Rozette | Luau |
|---|---|
| `let price = price_of(item)?;` | `if r._tag == "Err" then return r end`, then `local price = r._value`. The same `Err` table is passed on |
| The same, with another error type | `return { _tag = "Err", _value = LoadErr.From_from(r._value) }`. An error when there is no `impl From` |
| `r.unwrap_or(0)` | `if r._tag == "Err" then 0 else r._value` |

### Two levels

| Rozette | Luau |
|---|---|
| `None` | `nil`, always |
| `Some(None)` | `std.SOME_NONE` |
| `Some(Some(10))` | `10` |
| `Some(x)`, where `x` is an `Option` | `if x == nil then std.SOME_NONE else x` |

```rust
let a: Option<Option<number>> = None;
let b: Option<Option<number>> = Some(None);
let c: Option<Option<number>> = Some(Some(10));
```
Becomes:
```lua
local a: number? = nil
local b: number? = std.SOME_NONE
local c: number? = 10
```

- `SOME_NONE` means `Some(None)` and nothing else. It exists only in the generated Luau, so nobody can write it in Rozette.
- Taking off the outer `Some` (`unwrap()`, `unwrap_or()`, `?`, `match`, `if let`) turns `SOME_NONE` into `nil`. `x.unwrap_or(d)` is `if x == nil then d elseif x == std.SOME_NONE then nil else x`.
- `Ok(None)` stays `{ _tag = "Ok", _value = nil }`, because `_tag` already tells it apart from `Err`. Only `.ok()` turns it into `SOME_NONE`.
- Three or more levels is an error, because `SOME_NONE` can only tell two apart. In a list or map, two levels are already too many: in `[None, Some(None)]` both items would be `SOME_NONE`.
- A `None` in a variable, parameter, return value, struct field or tuple is plain `nil`. Only list items, map values and nested `Option`s need `SOME_NONE`.

Pick the function by type:

| Rozette | On | Luau |
|---|---|---|
| `.unwrap()` | `Option<T>` | `std.unwrap(x)` |
| `.unwrap()` | `Option<Option<T>>` | `std.unwrap_option(x)` |
| `.ok()` | `Result<T, E>` | `std.result_ok(x)` |
| `.ok()` | `Result<Option<T>, E>` | `std.result_ok_option(x)` |

## 6. Lists and maps

Rozette and Luau both start at 1, so an index is never shifted.

| Rozette | `[T]` | `[Option<T>]` |
|---|---|---|
| `list[i]` (read) | `std.unwrap(list[i])` | `std.unwrap_option(list[i])` |
| `list[i] = x` (write) | `list[i] = x` | `list[i] = if x == nil then std.SOME_NONE else x`. A written `None` is just `std.SOME_NONE` |
| `list.get(i)` | `list[i]` | `list[i]`, unchanged |
| `list.first()`, `.last()`, `.choose()` | the item, or `nil` when empty | the stored item, unchanged |
| `list.wrapped(i)` | `std.list_wrapped(list, i)` | same, then turn `SOME_NONE` into `nil` |
| `for item in list`, `.enumerate()` | the item | turn `SOME_NONE` into `nil` for each item |
| `list.len()` | `#list` | `#list`, counts `None` items |

- A read that can be nil gets a type with `?`: `local item: string? = items[9]`. Luau gives a list item the type `string` otherwise.
- Reading `list[i]` outside the list stops with an error. `.enumerate()` counts from 1.
- On `[Option<T>]`, the methods that return items unchanged give an `Option<Option<T>>`: `nil` means no such item, `SOME_NONE` means the item exists and is `None`.
- `HashMap<K, Option<V>>` works the same way. `None` values are stored as `SOME_NONE`, and `.get()` returns them unchanged: `nil` means the key is missing.
- **Why not plain `nil`:** it leaves a hole in a list, which breaks its length and loops, and it deletes a map key.
- Returning or passing a list doesn't copy it, so its length and every `SOME_NONE` are kept.
- `push(x)`, `insert(i, x)`, `contains(x)` and map values convert `x` the same way as a write. A plain `table.insert(list, nil)` adds nothing.
- `pop()` and `remove(i)` give the stored item unchanged, like `get(i)`.
- `.clone()` must keep `SOME_NONE` itself, not copy it.
- Writing outside a list, and `insert` or `remove` outside it, compile as they are, without a check.

| Rozette | Luau |
|---|---|
| `push`, `insert`, `pop`, `remove` | `table.insert`, `table.remove`. `pop()` and `remove(i)` give an `Option` |
| `contains(x)` | `table.find(list, x) ~= nil`. For structs, tuples, lists, maps and enums with data, a loop with the compare code of their type |
| `[0; 3]` | `table.create(3, 0)` |
| `map.insert(k, v)`, `map.remove(k)`, `map.get(k)` | `map[k] = v`, `map[k] = nil`, `map[k]` |
| `map.len()` | A loop that counts |
| `map.update(k, 0, \|n\| n + 5)` | Read `map[k]`, use `0` when it is `nil`, write the new value back |
| `list.iter()...` | One `for` loop for the whole chain, with no list in between |

Map keys follow Luau: tables and functions are found only by the same one. An `Option` can't be a key type, because `nil` can't be a key.

```rust
let slots: [Option<str>] = [Some("Sword"), None, Some("Potion")];
let item = slots[2];       // None
let first = slots.first(); // Some(Some("Sword"))
print(slots.len());        // 3
```
Becomes:
```lua
local slots: { string } = { "Sword", std.SOME_NONE, "Potion" }
local item: string? = std.unwrap_option(slots[2])
local first: string? = slots[1]
print(#slots) -- 3
```

## 7. Tuples and structs

```rust
let reward: (str, number) = ("Gems", 25);
print(reward.1);
```
Becomes:
```lua
local reward: { _1: string, _2: number } = { _1 = "Gems", _2 = 25 }
print(reward._1)
```

Named fields keep each value's type in Luau. A plain `{ "Gems", 25 }` would lose it.

### Copy or share

| Rozette | Without `Copy` | With `Copy` |
|---|---|---|
| `let b = a`, passing `a` by value | `local b = a`, the same table | `table.clone(a)`, and `Copy` structs inside it are cloned too |
| Passing `&a` or `&mut a` | the same table | the same table, never a copy |
| Changing a field | in place | in place, never a copy |

- A tuple counts as `Copy` when everything in it does: `number`, `str`, `bool`, `fn`, `Copy` structs and other such tuples. Such a tuple inside a `Copy` struct is cloned too.
- An enum with data follows the same rules as a struct.
- A value that has no other name, such as `Agent { ... }` or the result of a function, never needs a copy.
- `for` never copies the items, so `for mut item in list` changes them in place, also with `Copy`.

`.clone()` makes a separate table, including the structs and lists inside it. With only plain fields it is `table.clone(a)`. Otherwise it is `std.clone(a)`, because `table.clone` would still share what is inside.

### Functions

```rust
impl Agent {
    fn new(name: str) -> Agent { Agent { name, health: 100 } }
    fn heal(&mut self, amount: number) { self.health += amount; }
}
agent.heal(5);
```
Becomes:
```lua
type Agent = { name: string, health: number }

local Agent = {}

function Agent.new(name: string): Agent
    return { name = name, health = 100 }
end

function Agent.heal(self: Agent, amount: number)
    self.health += amount
end

Agent.heal(agent, 5)
```

- `Agent { ... }` is always a plain table. A struct gets a metatable only when it becomes `dyn`.
- Calls use the struct's table directly, `Agent.heal(agent, 5)`, because the type is known. Only `dyn` uses `item:Usable_label()`. So a struct that came through a RemoteEvent, which drops metatables, works like any other.
- All functions go in the struct's table, also those without `pub`. Those of a trait have the trait's name in front, see [Traits and generics](#11-traits-and-generics). `pub` is checked by the compiler and leaves nothing in the Luau.
- `print(a)` and `` `{a:?}` `` call a generated `Agent.debug(a)`, which gives `Agent { name: "Ellen", health: 100 }`.

### Assigning through `&mut`

`*target = Agent { name: "Ellen", health: 100 };` overwrites every field in place. A plain `target = { ... }` would only change the local variable.
```lua
target.name, target.health = "Ellen", 100
```

An enum with data can change to a variant with other fields, so `*action = Action::Heal(25);` is `std.replace(action, { _tag = "Heal", _1 = 25 })`, which clears the old fields first.

### Equality

- `a == b` needs `Eq` and becomes a generated function in the struct's table that compares every field. Lists, maps, tuples, Options and enums with data get compare code for their type too. Without `Eq` it is an error, because Luau's `==` only checks whether both are the same table.
- `PartialEq` is treated exactly the same as `Eq`.
- `a.ref_eq(b)` becomes Luau's `a == b`.

`a == b` on an `Agent` with `Eq` becomes `Agent.eq(a, b)`:
```lua
function Agent.eq(a: Agent, b: Agent): boolean
    return a.name == b.name and a.health == b.health
end
```

### References

`&` and `&mut` leave nothing in the Luau. Structs, lists, maps, tuples and enums with data are tables, which are already shared.

`str`, `bool`, `number`, `Option` and `fn` can't be changed through a reference, because Luau passes them by value or, for `fn`, already by reference:

- Types such as `&number` and `&mut number` are an error.
- `&5` is fine when the parameter is `&impl Trait` or `&T`, and so is `&self` in a trait. The type is known at compile time, and the value is passed as it is.
- `&mut self` in an `impl` on one of these types is an error. So is `&mut` or `&mut self` on an enum without data, which is a Luau string.

`get_mut()` does not exist.

## 8. Blocks, closures and sorting

A block becomes `do ... end`, and shadowing carries over:
```rust
let a: number = 10;
{
    let a: str = "Hello World";
    print(a); // Hello World
}
print(a); // 10
```
Becomes:
```lua
local a: number = 10
do
    local a: string = "Hello World"
    print(a)
end
print(a)
```

`move` first copies captured `number`, `str`, `bool` and `Copy` structs into a new local, because a Luau closure would otherwise see later changes. Other tables stay shared.
```rust
let mut coins = 1;
let show = move || coins;
coins = 5;
print(show()); // 1
```
Becomes:
```lua
local coins = 1
local coins_copy = coins
local show = function() return coins_copy end
coins = 5
print(show()) -- 1
```

`.sort()`, `.sort_by()` and `.sort_by_key()` must keep equal items in order, which `table.sort` does not do, so they need their own implementation. `.lua_sort()` is `table.sort`.

## 9. Modules

A module returns a table with its `pub` items.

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
Becomes:
```lua
-- MyScript
export type Agent = { name: string, health: number }

local my_script = {}
my_script.MAX_HEALTH = 100

function my_script.heal(agent: Agent)
    agent.health = my_script.MAX_HEALTH
end

return my_script
```
```lua
-- Another script
local my_script = require("@game/ReplicatedStorage/MyScript")
type Agent = my_script.Agent
local heal = my_script.heal
```

| Rozette | Luau |
|---|---|
| `crate::replicated_storage::my_script` | `require("@game/ReplicatedStorage/MyScript")` |
| `super::my_script` | `require("./MyScript")` |
| `super::super::my_script` | `require("../MyScript")` |
| `self::my_script` | `require("@self/MyScript")` |

- `crate` is the whole game, and the first name after it is the service.
- `use` follows Rust's file hierarchy. `require` abides by Luau rules and is not actively checked.
- **Files**, for Rojo:

| Rozette | Luau | Instance |
|---|---|---|
| `my_script.roze` | `my_script.luau` | ModuleScript |
| `my_script.server.roze` | `my_script.server.luau` | Script |
| `my_script.client.roze` | `my_script.client.luau` | LocalScript |
| `item_shop/mod.roze` or `item_shop/lib.roze` | `item_shop/init.luau` | The ModuleScript `item_shop`. The other files of the folder are inside it |

- Rojo makes a Folder instance from a folder without an `init` file, so a folder without `mod.roze` or `lib.roze` is an error, except the folder of a service. Both in one folder is an error too.
- Rojo's `default.project.json` says which folder belongs to which service. The compiler reads it for `crate::replicated_storage`.
- **Name lookup:** Rozette names are snake_case. Look up the real name: `my_script` matches `MyScript`, `myScript` or `my_script`. None or several matches is an error.
- `use` of a struct or enum also brings its Luau type, as with `type Agent` above.
- A `pub struct` with functions is in the module's table: `my_script.Agent = Agent`. The other file adds `local Agent = my_script.Agent`, so `Agent.eq` works there too.
- **Generated code can need more than the `pub` items:** the functions that a copied generic calls, the table of a struct without functions (for `Agent.debug`), or `number_Describe`. Put those in the module's table as well. `pub` is checked by the compiler, so this is safe.
- `pub use` copies the item into the module's table: `item_shop.price_tag = prices.price_tag`.
- Several `use` lines on one module share one `require`.
- `use a::{b, c}`, `use a::*`, `use a::b as c` and `pub use` work like in Rust. `mod` is not needed.
- **Luau modules that return one value:** `use crate::replicated_storage::my_script::default_value as increment_counter;` becomes `local increment_counter = require("@game/ReplicatedStorage/MyScript")`. If the returned function or variable has a name, that name works in place of `default_value`.
- Scripts in `StarterGui`, `StarterPack` and `StarterPlayer` run as copies, so `crate::` would load a different copy of the module. They should use `self::` and `super::`.
- A module runs once, the first time it is loaded. The server, each client and each Actor load their own copy and don't share its state.
- On the client, `require` does not wait for a module that hasn't loaded yet.

## 10. Enums, patterns and values

- `match` becomes an `if`/`elseif` chain where the last case is the `else`. All cases are handled, so it needs no check. `match (a, b)` checks both values without making a table.
- List patterns check the length first, then read the items.
- `if let` becomes a local and an `if`, inside `do ... end`, so the name is gone afterwards.
- `let...else` becomes a local and an `if` that leaves.
- `while let` becomes `while true do`. The pattern moves into the body, followed by a check that breaks, because Luau can't declare a local in the condition.
- A simple `if` as a value stays `if ... then ... else ...`. A longer `if`, a `match` or a `loop` as a value becomes `local x` first, and then normal code that fills it.
- `break 'search` sets `search_done`, which the outer loop checks.
- `1..3` becomes `for i = 1, 3 - 1 do`, `.rev()` and `.step_by()` become the step.

## 11. Traits and generics

- A trait's functions go in the struct's own table. A default function is copied into every type that doesn't write its own.
- **Names:** a trait's functions always have the trait in front: `Sword.Label_describe`. This includes the traits of `std`, such as `SaveErr.From_from`. Functions of a plain `impl Agent`, and the generated `Agent.eq` and `Agent.debug`, stay short.
- Two different traits with the same name get their module in front too: `my_script_Label_describe`.
- Operators are plain calls: `a + b` is `Wallet.Add_add(a, b)`. With two impls of one operator, the type is added: `Wallet.Mul_mul_number`, `Wallet.Mul_mul_Wallet`. `From` works the same way.
- Your own traits with type parameters always have the type at the end: `impl Convert<str> for Torch` is `Torch.Convert_convert_str`. A `dyn Convert<str>` needs the same name in every type, also in one with a single impl.
- An `impl` on something that isn't a struct or enum gets a table for that type and trait: `impl Describe for number` is `number_Describe`, and `coins.describe()` is `number_Describe.Describe_describe(coins)`.
- Associated types only exist in the compiler.

### dyn

A struct gets its metatable when it becomes `dyn`, not when it is created:

```rust
let rewards: [dyn Describe] = [torch, 5];
for reward in rewards { print(reward.describe()); }
```
Becomes:
```lua
local rewards: { dyn_Describe } = {
    setmetatable(torch, Torch) :: any,
    setmetatable({ _1 = 5 }, dyn_number_Describe) :: any,
}
for _, reward in rewards do
    print(reward:Describe_describe())
end
```

- `setmetatable` returns the same table, so changes show up in both places and `ref_eq()` is Luau's `==`. A struct with `Copy` is copied first, like in any other `let`: `setmetatable(table.clone(stats), Stats)`.
- `Torch.__index = Torch` is generated only when a `Torch` becomes `dyn` somewhere in the game.
- `:: any` is needed because the struct's Luau type doesn't list its functions.
- The long names also keep fields apart: `reward:describe()` would find a field called `describe` before the function.
- `dyn Convert<str>` works the same way: `item:Convert_convert_str()`. The type is `dyn_Convert_str`, and the wrapper of a number is `dyn_number_Convert_str`.
- A trait can't be `dyn` when one of its functions has no `self`, or uses `Self` as another parameter or the return type, like in Rust. That covers `From` and the operator traits. Taking `self` by value is fine.
- Enums with data work like structs.
- **Everything else is wrapped** in `{ _1 = value }`: `number`, `str`, `bool`, lists, maps, tuples, `Option`, `Result`, `fn`, Roblox instances and enums without data. The wrapper's functions pass `self._1` on. A wrapped list or map is still the same one inside. `ref_eq()` compares the wrappers, so two wraps of `5` are not equal.

```lua
local dyn_number_Describe = {}
dyn_number_Describe.__index = dyn_number_Describe

function dyn_number_Describe.Describe_describe(self: { _1: number }): string
    return number_Describe.Describe_describe(self._1)
end
```

### Generic functions and impl

`fn inspect(item: impl Usable)` is the short form of `fn inspect<T: Usable>(item: T)`. `-> impl Usable` is the one type that the function returns. Passing an item of a `[dyn Usable]` makes one more copy, `inspect_dyn_Usable`, which calls `item:Usable_label()`.

**Generic functions** are one shared function when that gives the right result. The compiler makes a copy for each type, such as `show_Sword`, when the body needs to know `T`:

- it calls a function of a trait: `T: Describe`, also `==`, printing or `.clone()` on a `T`
- `T` is a `Copy` struct, which needs `table.clone`
- `T` is an `Option`, which needs `std.SOME_NONE`

```rust
fn show<T: Describe>(item: &T) { print(item.describe()); }
show(&sword);
```
Becomes:
```lua
local function show_Sword(item: Sword)
    print(Sword.Describe_describe(item))
end
show_Sword(sword)
```

The copy goes in the file that calls the function. That file knows both the function and the type, while the function's own file may not be able to `require` the type's file without a cycle. When the type comes from a file it doesn't `use` itself, it adds a `require` for that file.

## 12. Roblox and declaration files

Declarations tell the compiler about code that is not written in Rozette, like `importc` and `importcpp` in Nim. They are normal `.roze` files, without an extension of their own, and leave nothing in the Luau.

```rust
impl Instance for Part {
    #[bridge(paste_name = "WaitForChild")]
    fn wait_for_child(&self, name: str, time_limit: Option<number>) -> Option<dyn Instance>;
}
```

- `paste_name` is the real Luau name. More settings can be added to `bridge` the same way.
- Everything that can be nil has the type `Option`.
- The build configuration says where these files are, and the path of `std`.

### Globals, properties and events

```rust
#[bridge(paste_name = "workspace")]
pub const workspace: Workspace;

pub struct Part {
    #[bridge(paste_name = "Anchored")]
    pub anchored: bool,
    #[bridge(paste_name = "Touched")]
    pub touched: Event<fn(Part)>,
}

impl<F> Event<F> {
    #[bridge(paste_name = "Connect")]
    pub fn connect(&self, run: F) -> Connection;
}
```

- A global is a `const` without a value. A property is a field, and an event is a field with the type `Event<fn(...)>`.
- `part.anchored = true` is `part.Anchored = true`, and `part.touched.connect(f)` is `part.Touched:Connect(f)`.
- A struct with `#[bridge]` fields can't be written as `Part { ... }`, because Roblox creates it.

### Return types worked out while compiling

```rust
#[bridge(paste_name = "GetService")]
pub fn get_service(&self, name: str) -> const {
    match name {
        "Players" => Players,
        _ => panic(`{name} is not a service`),
    }
};
```

- The `const` block runs in the compiler for each call and gives a type. It leaves nothing in the Luau: `game.get_service("Players")` is `game:GetService("Players")`.
- It can use the parameters whose value is known: a literal or a `const`.
- `panic` in the block is a compile error with that message, at the call.
- When the block needs a value that isn't known, the type is `luau_any`. `is_literal(name)` checks this, for a declaration that wants to give something else:

```rust
-> const {
    if !is_literal(name) {
        return dyn Instance; // the default would be luau_any
    }
    match name { ... }
}
```

- It can be a part of the return type: `Option<const { ... }>`.
- Only declarations can use it for now.

### luau_any

A Luau value of unknown type. Rozette code can use it without a declaration.

| Rozette, with `a: luau_any` | Luau |
|---|---|
| `a.IsA("Part")` | `a:IsA("Part")` |
| `a.Name`, `a.Name = "Door"` | `a.Name`, `a.Name = "Door"` |
| `(a.run)(5)`, for a function without `self` | `a.run(5)` |
| `let part: Part = a;` | `local part: Part = a`, without a check |

- Names are pasted exactly as written, not turned from snake_case, because there is no declaration that knows the real name.
- Everything that comes out of a `luau_any` is a `luau_any` too.
- Where Rozette needs to know the type, such as in `if`, `match` or `?`, it has to be given one first: `let is_part: bool = a.IsA("Part");`. For a value that can be nil, that is `Option<T>`.

### Instance and the metatable traits

There is no inheritance, like in Rust. `Instance` is a trait, and every Roblox class has it:

```rust
trait Instance: Index<"name", str> + NewIndex<"name", str> {
    fn wait_for_child(&self, name: str, time_limit: Option<number>) -> Option<dyn Instance>;
}

impl Instance for Part {
    #[bridge(paste_name = "WaitForChild")]
    fn wait_for_child(&self, name: str, time_limit: Option<number>) -> Option<dyn Instance>;
}

impl<T: Instance> NewIndex<"parent", T> for Part {}
```

- Everything a `Part` can do is written in its own `impl` blocks, including what comes from `Instance`. Generate these files from Roblox's API dump.
- `part.parent = folder` is allowed because `Folder` has the trait `Instance`. The Luau is `part.Parent = folder`.

| Trait | Metamethod | Says |
|---|---|---|
| `Index<"name", T>` | `__index` | Reading the field `name` gives a `T`. Traits have no fields, so this is how `name` works on a `dyn Instance` |
| `NewIndex<"name", T>` | `__newindex` | A `T` can be assigned to the field `name` |
| `Call<(A, B), R>` | `__call` | The value can be called with `A` and `B`, and gives an `R` |

- Operators already have their traits: `Add` for `__add`, and so on.
- These traits leave nothing in the Luau. Roblox's own metatables do the work.
- Text as a type parameter is only for these traits. It is the Rozette name of the field.
- Only declarations can use them for now. On your own structs it is an error, because those are plain tables.
- A Roblox object as `dyn Instance` needs no wrapper and no metatable, and calls use the `paste_name`: `item:WaitForChild("Map")`. For other traits it is wrapped, see [Traits and generics](#11-traits-and-generics).
- `Instance::new("Part", None)` belongs to the trait and gets its type from a `const` block, so it needs no type in front. It doesn't stop `Instance` from being used as `dyn`.

### Several return values

A Luau function that returns several values is declared with a tuple, and the values are packed into one:

```lua
local player, message = event:Wait()
local result = { _1 = player, _2 = message }
```

When the tuple is taken apart right away, as in `let (player, message) = event.wait();`, only the first line is needed.

### Build configuration

`conf.roze` is a data file with one object, written like a Rust struct:

```rust
Conf {
    source: "src",
    output: "out",
    std_luau: "@game/ReplicatedStorage/Std",
    declarations: ["declarations/roblox.roze"], // files or folders
    ..Default::default()
}
```

- It holds only values: objects, lists, `str`, `number`, `bool` and comments. No `let`, no functions, no math. `..Default::default()` is the only call.
- An object inside another one is written the same way, with its name: `ModConf { ... }`.
- `..Default::default()` fills in every field that isn't written. Without it, a missing field is an error, like in Rust. An unknown field is always an error.
- The defaults are whatever `impl Default for Conf` in the compiler says.
- It is deserialized straight into the compiler's own `Conf` struct, by a small reader of its own. It has the `.roze` extension, but the Rozette parser and type checker are not involved, and it doesn't become a script.

```rust
// In the compiler, which is written in Rust
#[derive(Deserialize)]
struct Conf {
    source: PathBuf,
    output: PathBuf,
    std_luau: String,           // the path for require
    declarations: Vec<PathBuf>,
}
```

A call writes every argument. `None` at the end is left out of the Luau: `Instance::new("Part", None)` is `Instance.new("Part")`.

RemoteEvents take any number of parameters of any type, like in Luau. A `dyn` value is an error, because Roblox copies the table without its metatable. The same goes for RemoteFunctions, BindableEvents, BindableFunctions and other Actors.

## 13. Errors and warnings

Say what to write instead whenever there is a replacement.

| Code | Report | Hint |
|---|---|---|
| Anything Luau can't do like Rust, and RULES.md doesn't cover | Error | |
| `i32`, `f64`, `String`, `&str`, `Vec<T>` and other Rust names | Error | The right type: `number`, `str`, `[T]` |
| `Box`, `Rc`, `Arc`, `RefCell`, raw pointers | Error: doesn't exist | |
| `Mutex` | Error: doesn't exist | `SharedTable::update(shared, key, fn)` between Actors |
| `println!`, `panic!`, `format!` and other macros | Error: no macros yet | `print`, `panic`, backticks |
| `list[0]`, `tuple.0` | Error: indexes start at 1 | |
| `reward.3` on a pair | Error: this tuple only has .1 and .2 | |
| `0..list.len()` or `1..list.len()` used to index `list` | Error | `for item in list` or `1..=list.len()` |
| `list[list.len() - 1]` | Warning | `.last()` |
| The types `&str`, `&bool`, `&number`, `&Option`, `&fn`, also with `&mut` | Error: builtin types cannot be referenced | Return the new value. Link `RULES.md#references-t-and-mut-t` |
| `&mut self` on those types, and `&mut` on an enum without data | Error: the change would be lost | Return the new value |
| `for mut item` over those types or enums without data | Error: the change would be lost | `list[i] = ...` |
| `get_mut()` | Error: doesn't exist for now | |
| `let mut b = a` on a shared struct, list or map, when `a` is not `mut` | Error: changing b would change a | `let mut a`, or `a.clone()` |
| Passing such an `a` to a `mut` parameter | Error: the function would change a | `let mut a`, or `a.clone()` |
| A folder without `mod.roze` or `lib.roze`, or with both | Error | |
| A closure that changes a variable or table from outside, without `let mut`. Also one that a function returned, so the compiler has to look inside that function | Error | `let mut add = ...` |
| `Copy` without `Clone`, or with a list or map inside, also in a tuple | Error | |
| `.clone()` without `Clone` | Error | `#[derive(Clone)]` |
| Derives other than `Eq`, `PartialEq`, `Clone` and `Copy`, and `<` and `>` on structs | Error: doesn't exist for now | |
| `char`, `entry()`, an iterator in a variable | Error: doesn't exist for now | `str`, `update()`, `.collect()` |
| An `Option` as the key type of a `HashMap` | Error | |
| `dyn` through remotes, bindables or to other Actors | Error: the metatable is lost | |
| Different types in one list, without `dyn` | Error | `let bag: [dyn Usable]` |
| `impl Trait` in a `let` or a struct field | Error: only for parameters and return values | Remove the type, or `dyn` |
| `dyn A + B` | Error: `dyn` takes one trait | |
| `dyn Add`, `dyn From<T>` and other traits with a function that has no `self`, or uses `Self` elsewhere | Error | `impl` for a parameter |
| `bow.describe()` when two traits of `bow` have it | Error | `Label::describe(&bow)` |
| `ref` and `&` in patterns | Error | |
| `async`, `await`, `unsafe`, `std::thread`, lifetimes | Error, with the texts in RULES.md | |
| `///` with nothing below it | Error | |
| Using something without `pub` from another file | Error | |
| `#[test]`, `#[cfg(test)]`, `#[should_panic]` | Error: tests don't exist for now | |
| `?` with another error type and no `impl From` | Error | |
| A Roblox argument left out | Error | `None` |
| A `luau_any` where the type has to be known, such as in `if` | Error | `let is_part: bool = ...` |
| `Index`, `NewIndex` or `Call` on your own struct | Error: only for declarations | |
| `-> const { ... }` outside a declaration | Error: doesn't exist for now | |
| `==` on a struct without `Eq` | Error | |
| `Option` nested three or more levels, or two inside a list or map | Error | |
| Sending anything that can hold `SOME_NONE` through remotes, bindables or to other Actors | Error: Roblox copies the tables, and the copy no longer equals `SOME_NONE` | |
| `pub` value that is `mut` | Error: `use` copies numbers, strings and bools, so later changes would be lost | A function that returns the value |
| Two modules that `use` each other | Error | |
| `use` that matches no module, or several | Error | |
| `use` on a Script or LocalScript | Error | |
| Client code that uses `ServerStorage` or `ServerScriptService` | Error | |

Example of the format:
```rust
fn work(n: &mut number) {}
//         ^^^^ Error: builtin types cannot be referenced.
//            | See: RULES.md#references-t-and-mut-t
```

Stops with an error while running: `unwrap()` on `None`, reading `list[i]` outside the list, and `wrapped()` on an empty list.

## 14. Later

- Error or warning when a list is changed while a `for` loops over it. For now it compiles, and items can be skipped.
- `get_mut()`, if the compiler can turn it into plain Luau.
- Macros.
- `entry()` on maps, and iterators kept in a variable (lazy evaluation).
- More derives: `Default`, `Hash`, `PartialOrd`, `Ord`.
- Simple `while let` patterns (`Some(x)`, enum checks) in the `while` condition itself.
- `as_u8()` and the others written in place instead of calling `std`.
- Associated types in the Luau, when asked for.
- Replacing the Rojo layer: the compiler does itself what `default.project.json` and Rojo do now.
- `IsA` as a proof of the type, such as `if let Some(part) = hit.is_a("Part")`. It returns a boolean, so it needs another setting in `bridge`.
- `SharedTable::update` on a missing key. Roblox's documentation doesn't say what the function gets. If it is `nil`, the parameter has to be an `Option`. Needs a try in Studio.
- Tests: `#[test]`, `#[cfg(test)]` and `#[should_panic]`. What is known about TestEZ: it runs a function per ModuleScript, finds only names ending in `.spec` by itself, can't load a Script or LocalScript, and is archived.
- Luau's own `export`, which is close to Rust's `pub`. It is still in Studio Beta, so keep returning a table. When it leaves beta, switch `pub` to it and then allow modules that `use` each other:
  ```lua
  export type Agent = { name: string, health: number }
  export const MAX_HEALTH = 100
  export function heal(agent: Agent)
      agent.health = MAX_HEALTH
  end
  ```
    - `export` only works at the top level, and a module that exports values can't also have a `return`.
    - The exported table is frozen once the module has loaded.
    - Modules that use `export` can `require` each other, but can only use each other's items inside functions.

## 15. Not decided yet

Nothing right now. When something turns up that RULES.md has no answer for, write it here and ask Domin before building it.
