---
name: rozette-examples
description: Writes example files (.roze) in Rozette, the Rust-like language that transpiles to Luau for Roblox, each with the Luau it should become. Use this whenever the user asks for a Rozette example, sample, demo, snippet or test file, mentions .roze files, or wants a Roblox feature shown in Rozette, even if they only say "write one for structs" or "add an example of closures" in this project.
---

# Writing Rozette examples

Rozette is Rust syntax that transpiles to Luau. Write the Rust you know, then apply the differences below. Anything not listed here works like Rust.

There is no compiler yet. An example is how the language gets checked, so a wrong guess that looks right is worse than an open question. When these rules don't settle something, mark it `OPEN` in the file.

## Steps

1. Pick one topic per file. Name the file after it in snake_case: `closures.roze`.
2. Write the Rozette code in small pieces, each with a comment that says what it shows and what it prints.
3. Write the Luau it becomes, using the [Luau table](#the-luau-it-becomes).
4. If a Luau interpreter is available, run the Luau and compare the output with your comments. The target is the newest Luau release, so ignore errors that only an older local version reports.
5. Go through the [checklist](#checklist).

Save files in `research/langauge_examples/` (spelled that way on disk) unless the user names another place.

## File layout

```text
// TOPIC
// The Luau this becomes is in the block comment at the bottom.

(Rozette code, with the printed result in a comment)

// ERRORS
// (code that must not compile)    error: (message, with what to write instead)

// OPEN: (anything these rules don't settle, and what you assumed)

/*
(the Luau)
*/
```

Code sits at the top level, without `fn main()`. Leave out `ERRORS` or `OPEN` when there is nothing to put there. Use simple Roblox themes such as coins, health, items and agents.

## Rust habits to change

These look right because they are right in Rust. Check for them in everything you write.

| Rust habit | Rozette |
|---|---|
| `i32`, `u8`, `f64`, `usize` | `number` |
| `String`, `&str`, `"Bob".to_string()` | `str`, `"Bob"` |
| `Vec<T>`, `[T; 3]`, `vec![1, 2]` | `[T]`, `[1, 2]` |
| `Fn(A) -> B`, `FnMut`, `FnOnce` | `fn(A) -> B` |
| `println!("{x}")`, `panic!("...")` | `print(x)`, `panic("...")` |
| `format!("Hi {name}")` | `` `Hi {name}` `` |
| `x as u32`, `x as f32` | `x.as_u32()`, `x.as_f32()` |
| `list[0]`, `tuple.0` | `list[1]`, `tuple.1` |
| `for i in 0..list.len()` | `for item in list` or `for i in 1..=list.len()` |
| `list.iter().enumerate()` from 0 | `list.enumerate()` from 1 |
| `list[list.len() - 1]` | `list.last().unwrap()` |
| `list[i % list.len()]` | `list.wrapped(i)` |
| `7 / 2` is 3 | 3.5. Write `(7 / 2).trunc()` for 3 |
| `fn add(n: &mut number)` | Return the new value: `fn add(n: number) -> number` |
| `Box`, `Rc`, `Arc`, `RefCell` | The value itself |
| `Mutex` | `SharedTable::update(shared, key, fn)` between Actors |
| `mod my_script;` | Only `use` |
| `use std::collections::HashMap;`, `use std::ops::Add;` | Nothing, they are always available |
| `Box<dyn Trait>`, `&dyn Trait` in a list | `dyn Trait` |
| `for item in list.iter_mut()` | `for mut item in list`. For numbers and other plain values: `list[i] = ...` |
| `*map.entry(k).or_insert(0) += 5` | `map.update(k, 0, \|n\| n + 5)` |
| `.filter(\|n\| **n > 2)`, `\|&n\|` | `.filter(\|n\| n > 2)` |
| `#[derive(Debug)]` | Nothing, every struct can be printed |
| `catch_unwind` | `pcall(\|\| ...)`, which gives a `Result<T, str>` |
| `assert_eq!(a, b)` | `assert_eq(a, b)` |
| `'A'` | `"A"` |

## Rules

**Indexing.** Lists, tuples and slices start at 1. `list[i]` stops with an error outside the list. `.get(i)`, `.first()`, `.last()` and `.choose()` (random item) return an `Option`. `.wrapped(i)` goes around at both ends, and the math goes inside: `list.wrapped(i + 1)`. It stops with an error on an empty list.

**Numbers.** `/` keeps decimals. `%` follows Rust (`-7 % 3` is -1), and `a.lua_mod(b)` gives Luau's 2. `as_u32()` and the other integer types drop the decimals, then wrap: `-1` becomes 4294967295. `as_i64()` and `as_u64()` are exact only up to 2^53. `as_f32()` and `as_f16()` round to that precision.

**Structs.** There is no ownership and no borrow checker, so nothing is ever moved.
- Without `Copy`, `let b = a` makes both names the same struct. With `#[derive(Clone, Copy)]` it copies.
- `let mut b = a` is an error when they are the same struct, list or map and `a` is not `mut`. So is passing it to a `mut` parameter.
- Tuples are copied when everything in them can be. Enums with data follow the same rules as structs.
- `.clone()` makes a separate struct, including the structs and lists inside. It needs `#[derive(Clone)]`, and `Copy` needs `Clone` next to it.
- `==` needs `#[derive(Eq)]` and compares every field. Write `Eq`, not `PartialEq` (they mean the same). `a.ref_eq(b)` checks for the same struct in memory.
- `*target = Agent { ... };` overwrites a `&mut Agent`.
- Only `Eq` (or `PartialEq`), `Clone` and `Copy` can be derived. `Copy` with a list or map inside is an error.
- Other files can only use `pub` fields.

**References.** For structs, lists, maps, tuples and enums. The types `&str`, `&bool`, `&number`, `&Option` and `&fn` are an error, also with `&mut`. Passing `&5` to an `&impl Usable` or `&T` works, and so does `&self` in a trait on a number, but `&mut self` there is an error. There is no `get_mut()`. `let first = &mut a;` is the same struct and never copies.

**Option.** Works like Rust. `Option<Option<T>>` is the deepest allowed, and in a list or map only `Option<T>`. `None` items in a list count in `.len()`, so on `[Option<str>]`, `list[2]` gives an `Option<str>` and `list.get(2)` an `Option<Option<str>>`. Such lists can't be sent through remotes, bindables or to other Actors. `.pop()` and `.remove(i)` give an `Option`.

**Errors.** `?` works on `Option` and `Result`, and converts the error with `From` when the types differ. `pcall(|| ...)` catches a panic and gives a `Result<T, str>`. The message starts with the script and line.

**Traits.** For a parameter write `impl Usable`, or `impl Usable + Describe`. The compiler knows its type. `impl` in a `let` or a struct field is an error. `dyn Usable` is for different types together, such as `[dyn Usable]`, and works on every type. `dyn Convert<str>` works too. `dyn A + B` and `dyn Add` are errors. When two traits share a function name, write `Label::describe(&bow)`.

**Patterns.** All of Rust's, except `ref` and `&`.

**Iterators.** They need `.iter()`, except `list.enumerate()`. They can't be kept in a variable.

**HashMap.** Any key type except `Option`. Structs, lists, tuples, enums with data and closures are found only by the same one in memory.

**Closures.** A closure that changes a variable or table from outside needs `let mut`, also when a function returned it. `move` copies captured `number`, `str`, `bool` and `Copy` structs. Everything else stays shared.

**Sorting.** `.sort()`, `.sort_by()` and `.sort_by_key()` keep equal items in order. `.lua_sort()` is faster and may not.

**Modules.** Names are snake_case, and `crate` is the whole game with the service first: `use crate::replicated_storage::my_script::{Agent, heal};`. `super::` is next to this module, `self::` is inside it.
- `my_script.roze` is a ModuleScript, `.server.roze` a Script, `.client.roze` a LocalScript. `item_shop/mod.roze` is the ModuleScript `item_shop`, with the other files of the folder inside it.
- For a Luau module that returns one value: `use crate::replicated_storage::my_script::default_value as increment_counter;`
- Use `self::` and `super::` for scripts in `StarterGui`, `StarterPack` and `StarterPlayer`.
- Errors: a `pub` value that is `mut`, two modules that `use` each other, `use` on a Script or LocalScript, and client code that uses `ServerStorage` or `ServerScriptService`.

**Roblox.** Names are snake_case, and declarations know the real name and type: `#[bridge(paste_name = "WaitForChild")]` in a normal `.roze` file. `::` for libraries and types (`task::wait(1)`, `Instance::new("Part", None)`), `.` for values (`part.touched.connect(...)`, `game.get_service("Players")`). Setting a property needs `let mut`. Write every argument, with `None` for one you leave out. `game.get_service("Players")` gives a `Players`, worked out while compiling. With a variable as the name it gives a `luau_any`: a Luau value of unknown type, whose fields and functions work without a declaration and are pasted exactly as written (`a.IsA("Part")` is `a:IsA("Part")`). `Instance` is a trait that every Roblox class has: `impl Instance` for a parameter, `dyn Instance` for a return value. A function that can return nil gives an `Option`, and so does reading a `SharedTable`. Waiting needs no `async`.

**Not in Rozette.** `async`, `await`, `unsafe`, `std::thread`, `#[test]`, `#[cfg(test)]` and lifetimes (`'a`) are errors. Loop labels (`'search:`) work.

## The Luau it becomes

`std` is the runtime library. Assume it is already loaded, and don't define it in the example.

| Rozette | Luau |
|---|---|
| `let`, `let mut`, `const` | `local` |
| `str`, `bool`, `[T]`, `Option<T>` | `string`, `boolean`, `{ T }`, `T?` |
| `("Gems", 25)`, `reward.1` | `{ _1 = "Gems", _2 = 25 }`, `reward._1` |
| `struct MyErr(str)` | `type MyErr = { _1: string }` |
| `Ok(v)`, `Err(e)` | `{ _tag = "Ok", _value = v }`, `{ _tag = "Err", _value = e }` |
| `None`, `Some(x)` | `nil`, `x`. When `x` is an `Option` itself: `if x == nil then std.SOME_NONE else x` |
| `Some(None)`, or a `None` item in a list or map | `std.SOME_NONE` |
| `x.unwrap()` | `std.unwrap(x)`, or `std.unwrap_option(x)` on `Option<Option<T>>` |
| `x.unwrap_or(d)` | `if x == nil then d else x`, never `x or d`: it breaks on `Some(false)`. On `Option<Option<T>>`: `if x == nil then d elseif x == std.SOME_NONE then nil else x` |
| `x?` on an `Option` | `if x == nil then return nil end`. On `Option<Option<T>>`, then turn `SOME_NONE` into `nil` |
| `r.ok()` | `std.result_ok(r)`, or `std.result_ok_option(r)` on `Result<Option<T>, E>` |
| `list[i]` (read) | `std.unwrap(list[i])`, or `std.unwrap_option(list[i])` on `[Option<T>]` |
| `list[i] = x`, `list.get(i)`, `list.len()` | `list[i] = x`, `list[i]`, `#list` |
| `for item in list`, `for (i, item) in list.enumerate()` | `for _, item in list do`, `for i, item in list do` |
| `list.wrapped(i)` | `std.list_wrapped(list, i)` |
| `for item in list`, `.wrapped(i)` on `[Option<T>]` | same as above, then `std.unwrap_option(item)` to turn `SOME_NONE` into `nil` |
| `.get(i)`, `.first()`, `.last()`, `.choose()` on `[Option<T>]` | the stored item, unchanged |
| `a % b`, `a.lua_mod(b)` | `math.fmod(a, b)`, `a % b` |
| `let b = a` on a `Copy` struct, or a tuple with only such values | `local b = table.clone(a)`, also cloning `Copy` structs and tuples inside |
| `*target = Agent { name: "Ellen", health: 100 }` | `target.name, target.health = "Ellen", 100` |
| `*action = Action::Heal(25)` on an enum with data | `std.replace(action, { _tag = "Heal", _1 = 25 })` |
| `impl Agent { ... }` | functions in `local Agent = {}`: `function Agent.heal(self: Agent, ...)` |
| `impl Label for Agent { ... }` | in the same table, with the trait in front: `Agent.Label_describe` |
| `impl Label for number { ... }` | `local number_Label = {}` with `number_Label.Label_describe`, called directly |
| `Agent { ... }` | `{ ... }`, a plain table |
| `Agent::new("Bob")`, `agent.heal(5)` | `Agent.new("Bob")`, `Agent.heal(agent, 5)` |
| `a == b` with `Eq`, `a.ref_eq(b)` | `Agent.eq(a, b)`, `a == b` |
| `a == b` on tuples and lists | a generated function that compares every value |
| `print(a)`, `` `{a:?}` `` on a struct | `Agent.debug(a)` |
| `a.clone()` | `table.clone(a)`, or `std.clone(a)` when there are structs, lists or maps inside |
| `a + b`, `a += b` | `Wallet.Add_add(a, b)`, `Wallet.AddAssign_add_assign(a, b)` |
| Two `impl Mul<...>` on one struct | `Wallet.Mul_mul_number`, `Wallet.Mul_mul_Wallet` |
| `impl Convert<str> for Torch`, your own trait with type parameters | always with the type: `Torch.Convert_convert_str`, on a `dyn` `item:Convert_convert_str()` |
| A trait's default function | copied into the table of each type that doesn't write its own |
| A struct that becomes `dyn Usable` | `setmetatable(torch, Torch) :: any`, with `Torch.__index = Torch` below `local Torch = {}`. With `Copy`: `table.clone(torch)` first |
| A `number` or other non-struct that becomes `dyn Describe` | `setmetatable({ _1 = 5 }, dyn_number_Describe) :: any`. That table's functions pass `self._1` on to `number_Describe` |
| `item.label()` on a `dyn Usable` | `item:Usable_label()` |
| `fn inspect(item: impl Usable)` | one copy for each type: `inspect_Torch`, and `inspect_dyn_Usable` for a `dyn` |
| `fn show<T>` | one shared function |
| `fn show<T: Describe>`, or `T` is an `Option` or `Copy` struct | one copy for each type: `show_Sword`, `show_Pet` |
| `Action::Heal(25)`, `Action::Move { x: 1 }` | `{ _tag = "Heal", _1 = 25 }`, `{ _tag = "Move", x = 1 }` |
| An enum where no variant has data | `"Common"` |
| `match` | `if`/`elseif`, the last case is the `else` |
| `if let` | `do`, a local, an `if`, `end` |
| `let...else`, `while let` | a local, then `if x == nil then` leave. `while let` does it inside `while true do` |
| `match`, `loop` or a longer `if` as a value | `local x` first, then filled |
| `break 'search` | `local search_done`, checked by the outer loop |
| `(1..=3).rev()`, `.step_by(4)` | `for i = 3, 1, -1 do`, `for i = 1, 10, 4 do` |
| `r?` on a `Result` | `if r._tag == "Err" then return r end`. With `From`: a new `Err` with `LoadErr.From_from(r._value)` |
| `r.unwrap_or(d)` on a `Result` | `if r._tag == "Err" then d else r._value` |
| `panic("...")`, `pcall(f)` | `error("...")`, `std.pcall(f)` |
| `.trunc()`, `.as_u8()` | `std.trunc(n)`, `std.as_u8(n)` |
| `.push(x)`, `.pop()`, `.insert(i, x)`, `.remove(i)`, `.contains(x)` | `table.insert`, `table.remove`, `table.find(list, x) ~= nil`. `contains` on structs, tuples, lists and enums with data is a loop that compares the values. On `[Option<T>]`, `x` is converted like in `Some(x)` |
| `[0; 3]` | `table.create(3, 0)` |
| `HashMap<str, number>` | `{ [string]: number }`. `.len()` counts in a loop |
| `.iter().filter(...).map(...).collect()` | one `for` loop |
| `let end = 5` | `local end_ = 5`, for all Luau reserved words, and for globals that generated code uses, such as `error`, `table` and `math` |
| A function called above its definition | moved up. Two that call each other: `local a, b` first |
| `//`, `///` | `--`, `---` |
| `part.touched.connect(f)`, `task::wait(1)` | `part.Touched:Connect(f)`, `task.wait(1)` |
| `{ ... }` | `do ... end` |
| `move \|\| coins` | `local coins_copy = coins` first, and the function uses the copy |
| `.lua_sort()` | `table.sort` |
| `crate::replicated_storage::my_script` | `require("@game/ReplicatedStorage/MyScript")` |
| `super::my_script`, `super::super::my_script` | `require("./MyScript")`, `require("../MyScript")` |
| `self::my_script` | `require("@self/MyScript")` |

`Agent.eq` is generated for each struct with `Eq`:
```lua
function Agent.eq(a: Agent, b: Agent): boolean
    return a.name == b.name and a.health == b.health
end
```

A module returns a table with its `pub` items, and types use `export type`. A struct with functions is exported too: `my_script.Agent = Agent`.
```lua
export type Agent = { name: string, health: number }
local my_script = {}
my_script.MAX_HEALTH = 100
function my_script.heal(agent: Agent)
    agent.health = my_script.MAX_HEALTH
end
return my_script
```
The file that uses it:
```lua
local my_script = require("@game/ReplicatedStorage/MyScript")
type Agent = my_script.Agent
local heal = my_script.heal
```
Don't use Luau's own `export` for values or functions. It is still in beta.

## Mark these OPEN

What is open is in the last section of `research/COMPILER.md`. If a topic needs something these rules don't settle, write the Rozette like Rust, write the simplest Luau that behaves the same, and add an `OPEN` line that says what you assumed.

## Example

`list_basics.roze`:

```rust
// LIST BASICS
// The Luau this becomes is in the block comment at the bottom.

// Lists start at 1.
let items: [str] = ["Sword", "Shield", "Potion"];
print(items[1]);   // Sword
print(items.len()); // 3

// Loop over the items. Use enumerate() when you need the index.
for (i, item) in items.enumerate() {
    print(`{i}: {item}`); // 1: Sword, 2: Shield, 3: Potion
}

// get() returns an Option, so a missing item is not an error.
let missing = items.get(5).unwrap_or("Nothing");
print(missing); // Nothing

// wrapped() goes around: after the last item comes the first.
print(items.wrapped(items.len() + 1)); // Sword

// ERRORS
// items[0]                          error: indexes start at 1
// for i in 0..items.len() {         error: use `for item in items` or `1..=items.len()`
//     print(items[i]);
// }

/*
local items: { string } = { "Sword", "Shield", "Potion" }
print(std.unwrap(items[1]))
print(#items)

for i, item in items do
    print(`{i}: {item}`)
end

local missing = items[5]
missing = if missing == nil then "Nothing" else missing
print(missing)

print(std.list_wrapped(items, #items + 1))
*/
```

## Checklist

- No index 0, no `.0`, no `0..list.len()`, no `list.len() - 1`.
- No Rust type names, no `!` macros, no `as`.
- No `&number`, `&str`, `&bool`, `&Option` or `&fn` as a type, and no `&mut` on them.
- Every `==` between structs has `Eq` on that struct.
- The Luau reads lists with `std.unwrap(...)` and never uses `x or default` for an `Option`.
- Names, values and order are the same in the Rozette and the Luau.
- Every printed result in a comment is what the Luau prints.
- Everything you had to guess has an `OPEN` line.
