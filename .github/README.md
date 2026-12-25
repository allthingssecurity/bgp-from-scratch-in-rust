# BGP from Scratch in Rust: the code

This is the code for the book **BGP from Scratch in Rust: Build the program that tells the internet the way**, by Shashank Mohan Jain.

BGP is how the networks of the internet tell each other the way. The program is called **signpost**. It runs five small networks on your
computer, which talk to each other in BGP. You can close roads, make false announcements, and see where a letter goes. It also reads a public copy of the
whole internet's table, and it can talk to BIRD, a program that networks use.

signpost uses only the Rust standard library. **It is for learning.** Everything stays on 127.0.0.1. Do not connect it to a network of the internet, and never
announce a block there that is not yours.

## Try it

You need git and Rust from [rustup](https://rustup.rs). The programs were tested on macOS on an Apple M-series Mac.

```
git clone https://github.com/allthingssecurity/bgp-from-scratch-in-rust.git
cd bgp-from-scratch-in-rust/code
cargo run -- country letter Mill 10.5.7.20
```

After `country` you can write several of these, one after the other:

| Words | What happens |
|---|---|
| `letter Mill 10.5.7.20` | a letter goes from Mill to this address, step by step |
| `close Bridge Harbour` | the road between the two is closed |
| `leave Harbour` | all roads to Harbour are closed |
| `build Mill Harbour` | a new road between equals; `build all` joins every village to every other one |
| `claim Bridge 10.1.7.0/24` | Bridge says that this block is its own |
| `pretend Bridge 10.3.0.0/16 Hill` | Bridge invents a way to Hill |
| `careless Mill` | Mill tells everybody everything |
| `check owners all`, `check ways all` | the villages look in the public lists |

`cargo run -- world 8.8.8.8` reads a table of the internet, from chapter 7. `cargo run -- meet BIRD` talks to BIRD, which `bird/start.sh` starts in Docker.

## One tag for each chapter

`git checkout ch05` gives the code as it stands at the end of chapter 5.

| Tag | Chapter | What is new |
|---|---|---|
| `ch01` | Villages and signposts | the program can say its name |
| `ch02` | Two neighbours say hello | OPEN, KEEPALIVE and NOTIFICATION |
| `ch03` | "You can reach this through me" | blocks of addresses, and UPDATE |
| `ch04` | Which way is best? | all five villages, and letters |
| `ch05` | Bad news travels | closed roads |
| `ch06` | Money decides | who pays whom |
| `ch07` | The whole internet in a file | the reader for the world's table |
| `ch08` | Somebody says that they are you | false claims and leaks |
| `ch09` | A signed list of owners | two public lists |
| `ch10` | The day a company vanished | the talk with BIRD |

The code has the MIT licence, see `LICENSE`. The small table in `code/world` comes from RouteViews (www.routeviews.org), under CC BY 4.0.
