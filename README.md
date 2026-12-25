# libsbf

A no_std parser for the SBF (Septentrio Binary Format) using the
[sans-io](https://sans-io.readthedocs.io/) philosophy.

## Writing

`write_block` writes one message as a complete SBF block. `write_frame` writes several
blocks back to back, as a receiver sends them in a single UDP datagram:

```rust
use libsbf::{write_frame, EndOfMeas, EndOfPVT, Messages};

let tow = Some(100_000);
let wnc = Some(2300);
let frame = write_frame(&[
    Messages::EndOfMeas(EndOfMeas { tow, wnc, padding: vec![] }),
    Messages::EndOfPVT(EndOfPVT { tow, wnc, padding: vec![] }),
])?;
```

Make sure to call `update_fields` on messages containing derived fields, such as `n`,
`sb_length` and `sb_list`, after changing them.

Each block is written with the revision that matches the fields of the message. `INSSupport`
holds undocumented raw bytes, so it carries its own `revision`. A frame is limited to 65507
bytes, the largest UDP payload over IPv4.

## Fuzz Testing

There is a fuzz test written for the base parser. To run the test do
the following:

```
nix develop
cd sbf-parser-fuzz
cargo afl build --release
cargo afl fuzz -i in -o out ../target/release/sbf-parser-fuzz

## fuzz testing std iterator
cargo afl build --bin reader-fuzz --release
cargo afl fuzz -i in -o out ../target/release/sbf-parser-fuzz
```
