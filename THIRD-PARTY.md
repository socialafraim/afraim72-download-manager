# THIRD-PARTY.md

Dependencies of the AFRAIM72 Rust workspace, generated from `RUST/Cargo.lock` by
`RUST/tools/licence_wall.py`. Do not edit by hand: re-run the script after any
dependency change.

**397 packages** are resolved in `Cargo.lock` (379 unique names, every
target and every optional feature). Of those, **203 packages** are linked into the
shipped Windows binaries (`x86_64-pc-windows-msvc`); the `Windows build` column says
which. The four workspace crates are included.

Licences are read from the crates.io API for the exact version in the lock (the sparse
index does not carry the licence field), and from `RUST/Cargo.toml` for the workspace
crates.

## License summary

| License expression | Packages |
|---|---|
| MIT OR Apache-2.0 | 181 |
| MIT | 91 |
| Apache-2.0 OR MIT | 22 |
| MIT/Apache-2.0 | 20 |
| Unicode-3.0 | 18 |
| Zlib OR Apache-2.0 OR MIT | 16 |
| Apache-2.0 | 8 |
| Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | 5 |
| MPL-2.0 | 5 |
| Unlicense OR MIT | 4 |
| Apache-2.0/MIT | 3 |
| BSD-3-Clause | 3 |
| BSD-2-Clause OR Apache-2.0 OR MIT | 2 |
| BSD-3-Clause OR MIT OR Apache-2.0 | 2 |
| CC0-1.0 OR MIT-0 OR Apache-2.0 | 2 |
| MIT OR Apache-2.0 OR LGPL-2.1-or-later | 2 |
| Unlicense/MIT | 2 |
| Zlib | 2 |
| (MIT OR Apache-2.0) AND Unicode-3.0 | 1 |
| 0BSD OR MIT OR Apache-2.0 | 1 |
| Apache-2.0 AND MIT | 1 |
| Apache-2.0 OR BSL-1.0 | 1 |
| Apache-2.0 WITH LLVM-exception | 1 |
| BSD-3-Clause AND BSD-2-Clause | 1 |
| ISC | 1 |
| MIT OR Apache-2.0 OR Zlib | 1 |
| MIT OR Zlib OR Apache-2.0 | 1 |

## Weak copyleft packages (disclosed)

These packages are under a file-level copyleft licence. They are used unmodified as
dependencies; the licence text and version are named here as the licence requires.

| Package | Version | License expression |
|---|---|---|
| cssparser | 0.38.0 | MPL-2.0 |
| cssparser-macros | 0.7.1 | MPL-2.0 |
| dtoa-short | 0.3.5 | MPL-2.0 |
| option-ext | 0.2.0 | MPL-2.0 |
| selectors | 0.41.0 | MPL-2.0 |

## Dual-licensed packages with a copyleft alternative

These packages offer a copyleft licence as ONE alternative. The permissive
alternative is the one this project relies on; none of them is copyleft-only.

| Package | Version | License expression |
|---|---|---|
| r-efi | 5.3.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later |
| r-efi | 6.0.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later |

## Packages

| Package | Version | License | Windows build | Source |
|---|---|---|---|---|
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 | yes | https://github.com/oyvindln/adler2 |
| aes | 0.8.4 | MIT OR Apache-2.0 | yes | https://github.com/RustCrypto/block-ciphers |
| afraim72-cli | 2.18.3 | Apache-2.0 | yes | workspace crate (this repository) |
| afraim72-core | 2.18.3 | Apache-2.0 | yes | workspace crate (this repository) |
| afraim72-ui | 2.18.3 | Apache-2.0 | yes | workspace crate (this repository) |
| afraim72-webui | 2.18.3 | Apache-2.0 | yes | workspace crate (this repository) |
| aho-corasick | 1.1.5 | Unlicense OR MIT | yes | https://github.com/BurntSushi/aho-corasick |
| android_system_properties | 0.1.7 | MIT OR Apache-2.0 | no | https://github.com/nical/android_system_properties |
| arbitrary | 1.5.0 | MIT OR Apache-2.0 | no | https://github.com/rust-fuzz/arbitrary/ |
| async-channel | 2.5.0 | Apache-2.0 OR MIT | no | https://github.com/smol-rs/async-channel |
| atk | 0.19.0 | MIT | no | https://github.com/gtk-rs/gtk3-rs |
| atk-sys | 0.19.0 | MIT | no | https://github.com/gtk-rs/gtk3-rs |
| atomic-waker | 1.1.2 | Apache-2.0 OR MIT | yes | https://github.com/smol-rs/atomic-waker |
| autocfg | 1.5.1 | Apache-2.0 OR MIT | yes | https://github.com/cuviper/autocfg |
| base64 | 0.22.1 | MIT OR Apache-2.0 | yes | https://github.com/marshallpierce/rust-base64 |
| base64 | 0.23.1 | MIT OR Apache-2.0 | yes | https://github.com/marshallpierce/rust-base64 |
| bit-set | 0.11.1 | Apache-2.0 OR MIT | no | https://github.com/contain-rs/bit-vec |
| bit-vec | 0.10.2 | Apache-2.0 OR MIT | no | https://github.com/contain-rs/bit-vec |
| bitflags | 2.13.2 | MIT OR Apache-2.0 | yes | https://github.com/bitflags/bitflags |
| block-buffer | 0.10.4 | MIT OR Apache-2.0 | yes | https://github.com/RustCrypto/utils |
| block-buffer | 0.12.2 | MIT OR Apache-2.0 | no | https://github.com/RustCrypto/utils |
| block-padding | 0.3.3 | MIT OR Apache-2.0 | yes | https://github.com/RustCrypto/utils |
| block2 | 0.6.2 | MIT | no | https://github.com/madsmtm/objc2 |
| bumpalo | 3.20.4 | MIT OR Apache-2.0 | yes | https://github.com/fitzgen/bumpalo |
| byteorder | 1.5.1 | Unlicense OR MIT | yes | https://github.com/BurntSushi/byteorder |
| bytes | 1.12.2 | MIT | yes | https://github.com/tokio-rs/bytes |
| bzip2 | 0.5.2 | MIT OR Apache-2.0 | yes | https://github.com/trifectatechfoundation/bzip2-rs |
| bzip2-sys | 0.1.13+1.0.8 | MIT/Apache-2.0 | yes | https://github.com/alexcrichton/bzip2-rs |
| cairo-rs | 0.22.11 | MIT | no | https://github.com/gtk-rs/gtk-rs-core |
| cairo-sys-rs | 0.22.9 | MIT | no | https://github.com/gtk-rs/gtk-rs-core |
| cbc | 0.1.2 | MIT OR Apache-2.0 | no | https://github.com/RustCrypto/block-modes |
| cc | 1.12.0 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/cc-rs |
| cesu8 | 1.1.0 | Apache-2.0/MIT | no | https://github.com/emk/cesu8-rs |
| cfg-expr | 0.20.11 | MIT OR Apache-2.0 | no | https://github.com/EmbarkStudios/cfg-expr |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/cfg-if |
| chrono | 0.4.45 | MIT OR Apache-2.0 | yes | https://github.com/chronotope/chrono |
| cipher | 0.4.4 | MIT OR Apache-2.0 | yes | https://github.com/RustCrypto/traits |
| combine | 4.6.9 | MIT | no | https://github.com/Marwes/combine |
| concurrent-queue | 2.5.0 | Apache-2.0 OR MIT | no | https://github.com/smol-rs/concurrent-queue |
| const-oid | 0.10.3 | Apache-2.0 OR MIT | no | https://github.com/RustCrypto/formats |
| constant_time_eq | 0.3.1 | CC0-1.0 OR MIT-0 OR Apache-2.0 | yes | https://github.com/cesarb/constant_time_eq |
| cookie | 0.18.3 | MIT OR Apache-2.0 | yes | https://github.com/SergioBenitez/cookie-rs |
| core-foundation | 0.10.1 | MIT OR Apache-2.0 | no | https://github.com/servo/core-foundation-rs |
| core-foundation-sys | 0.8.7 | MIT OR Apache-2.0 | no | https://github.com/servo/core-foundation-rs |
| core-graphics | 0.25.0 | MIT OR Apache-2.0 | no | https://github.com/servo/core-foundation-rs |
| core-graphics-types | 0.2.0 | MIT OR Apache-2.0 | no | https://github.com/servo/core-foundation-rs |
| cpufeatures | 0.2.17 | MIT OR Apache-2.0 | yes | https://github.com/RustCrypto/utils |
| cpufeatures | 0.3.1 | MIT OR Apache-2.0 | no | https://github.com/RustCrypto/utils |
| crc | 3.4.0 | MIT OR Apache-2.0 | yes | https://github.com/mrhooray/crc-rs.git |
| crc-catalog | 2.5.0 | MIT OR Apache-2.0 | yes | https://github.com/akhilles/crc-catalog.git |
| crc32fast | 1.5.6 | MIT OR Apache-2.0 | yes | https://github.com/srijs/rust-crc32fast |
| crossbeam-channel | 0.5.17 | MIT OR Apache-2.0 | yes | https://github.com/crossbeam-rs/crossbeam |
| crossbeam-utils | 0.8.23 | MIT OR Apache-2.0 | yes | https://github.com/crossbeam-rs/crossbeam |
| crypto-common | 0.1.7 | MIT OR Apache-2.0 | yes | https://github.com/RustCrypto/traits |
| crypto-common | 0.2.2 | MIT OR Apache-2.0 | no | https://github.com/RustCrypto/traits |
| cssparser | 0.38.0 | MPL-2.0 | no | https://github.com/servo/rust-cssparser |
| cssparser-macros | 0.7.1 | MPL-2.0 | no | https://github.com/servo/rust-cssparser |
| dbus | 0.9.12 | Apache-2.0/MIT | no | https://github.com/diwic/dbus-rs |
| deflate64 | 0.1.12 | MIT | yes | https://github.com/anatawa12/deflate64-rs |
| deranged | 0.5.9 | MIT OR Apache-2.0 | yes | https://github.com/jhpratt/deranged |
| derive_arbitrary | 1.5.0 | MIT OR Apache-2.0 | no | https://github.com/rust-fuzz/arbitrary |
| derive_more | 2.1.1 | MIT | no | https://github.com/JelteF/derive_more |
| derive_more-impl | 2.1.1 | MIT | no | https://github.com/JelteF/derive_more |
| digest | 0.10.7 | MIT OR Apache-2.0 | yes | https://github.com/RustCrypto/traits |
| digest | 0.11.3 | MIT OR Apache-2.0 | no | https://github.com/RustCrypto/traits |
| dirs | 7.0.0 | MIT OR Apache-2.0 | no | https://codeberg.org/dirs/dirs-rs |
| dirs-sys | 0.5.0 | MIT OR Apache-2.0 | no | https://github.com/dirs-dev/dirs-sys-rs |
| dispatch2 | 0.3.1 | Zlib OR Apache-2.0 OR MIT | no | https://github.com/madsmtm/objc2 |
| displaydoc | 0.2.7 | MIT OR Apache-2.0 | yes | https://github.com/yaahc/displaydoc |
| dlib | 0.5.3 | MIT | no | https://github.com/elinorbgr/dlib |
| dlopen2 | 0.8.2 | MIT | no | https://github.com/OpenByteDev/dlopen2 |
| dlopen2_derive | 0.4.3 | MIT | no | https://github.com/OpenByteDev/dlopen2 |
| dom_query | 0.30.0 | MIT | no | https://github.com/niklak/dom_query |
| downcast-rs | 1.2.1 | MIT/Apache-2.0 | no | https://github.com/marcianx/downcast-rs |
| dpi | 0.1.2 | Apache-2.0 AND MIT | yes | https://github.com/rust-windowing/winit |
| dtoa | 1.0.11 | MIT OR Apache-2.0 | no | https://github.com/dtolnay/dtoa |
| dtoa-short | 0.3.5 | MPL-2.0 | no | https://github.com/upsuper/dtoa-short |
| dunce | 1.0.5 | CC0-1.0 OR MIT-0 OR Apache-2.0 | yes | https://gitlab.com/kornelski/dunce |
| equivalent | 1.0.3 | Apache-2.0 OR MIT | yes | https://github.com/indexmap-rs/equivalent |
| errno | 0.3.15 | MIT OR Apache-2.0 | no | https://github.com/lambda-fairy/rust-errno |
| event-listener | 5.4.2 | Apache-2.0 OR MIT | no | https://github.com/smol-rs/event-listener |
| event-listener-strategy | 0.5.4 | Apache-2.0 OR MIT | no | https://github.com/smol-rs/event-listener-strategy |
| fastrand | 2.5.0 | Apache-2.0 OR MIT | no | https://github.com/smol-rs/fastrand |
| field-offset | 0.3.6 | MIT OR Apache-2.0 | no | https://github.com/Diggsey/rust-field-offset |
| filetime | 0.2.30 | MIT/Apache-2.0 | yes | https://github.com/alexcrichton/filetime |
| find-msvc-tools | 0.1.16 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/cc-rs |
| flate2 | 1.1.11 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/flate2-rs |
| foldhash | 0.2.0 | Zlib | no | https://github.com/orlp/foldhash |
| foreign-types | 0.3.2 | MIT/Apache-2.0 | no | https://github.com/sfackler/foreign-types |
| foreign-types | 0.5.0 | MIT/Apache-2.0 | no | https://github.com/sfackler/foreign-types |
| foreign-types-macros | 0.2.4 | MIT/Apache-2.0 | no | https://github.com/sfackler/foreign-types |
| foreign-types-shared | 0.1.1 | MIT/Apache-2.0 | no | https://github.com/sfackler/foreign-types |
| foreign-types-shared | 0.3.1 | MIT/Apache-2.0 | no | https://github.com/sfackler/foreign-types |
| form_urlencoded | 1.2.3 | MIT OR Apache-2.0 | yes | https://github.com/servo/rust-url |
| futures-channel | 0.3.34 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/futures-rs |
| futures-core | 0.3.34 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/futures-rs |
| futures-executor | 0.3.34 | MIT OR Apache-2.0 | no | https://github.com/rust-lang/futures-rs |
| futures-io | 0.3.34 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/futures-rs |
| futures-macro | 0.3.34 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/futures-rs |
| futures-sink | 0.3.34 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/futures-rs |
| futures-task | 0.3.34 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/futures-rs |
| futures-util | 0.3.34 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/futures-rs |
| gdk | 0.19.0 | MIT | no | https://github.com/gtk-rs/gtk3-rs |
| gdk-pixbuf | 0.22.11 | MIT | no | https://github.com/gtk-rs/gtk-rs-core |
| gdk-pixbuf-sys | 0.22.9 | MIT | no | https://github.com/gtk-rs/gtk-rs-core |
| gdk-sys | 0.19.0 | MIT | no | https://github.com/gtk-rs/gtk3-rs |
| gdkwayland-sys | 0.19.0 | MIT | no | https://github.com/gtk-rs/gtk3-rs |
| gdkx11 | 0.19.0 | MIT | no | https://github.com/gtk-rs/gtk3-rs |
| gdkx11-sys | 0.19.0 | MIT | no | https://github.com/gtk-rs/gtk3-rs |
| generic-array | 0.14.7 | MIT | yes | https://github.com/fizyk20/generic-array.git |
| getrandom | 0.2.17 | MIT OR Apache-2.0 | yes | https://github.com/rust-random/getrandom |
| getrandom | 0.3.4 | MIT OR Apache-2.0 | yes | https://github.com/rust-random/getrandom |
| getrandom | 0.4.3 | MIT OR Apache-2.0 | yes | https://github.com/rust-random/getrandom |
| gio | 0.22.11 | MIT | no | https://github.com/gtk-rs/gtk-rs-core |
| gio-sys | 0.22.11 | MIT | no | https://github.com/gtk-rs/gtk-rs-core |
| glib | 0.22.11 | MIT | no | https://github.com/gtk-rs/gtk-rs-core |
| glib-macros | 0.22.11 | MIT | no | https://github.com/gtk-rs/gtk-rs-core |
| glib-sys | 0.22.11 | MIT | no | https://github.com/gtk-rs/gtk-rs-core |
| gobject-sys | 0.22.9 | MIT | no | https://github.com/gtk-rs/gtk-rs-core |
| gtk | 0.19.0 | MIT | no | https://github.com/gtk-rs/gtk3-rs |
| gtk-sys | 0.19.0 | MIT | no | https://github.com/gtk-rs/gtk3-rs |
| gtk3-macros | 0.19.0 | MIT | no | https://github.com/gtk-rs/gtk3-rs |
| hashbrown | 0.17.2 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/hashbrown |
| heck | 0.5.0 | MIT OR Apache-2.0 | no | https://github.com/withoutboats/heck |
| hex | 0.4.3 | MIT OR Apache-2.0 | yes | https://github.com/KokaKiwi/rust-hex |
| hmac | 0.12.1 | MIT OR Apache-2.0 | yes | https://github.com/RustCrypto/MACs |
| html5ever | 0.40.1 | MIT OR Apache-2.0 | no | https://github.com/servo/html5ever |
| http | 1.6.0 | MIT OR Apache-2.0 | yes | https://github.com/hyperium/http |
| http-body | 1.1.0 | MIT | yes | https://github.com/hyperium/http-body |
| http-body-util | 0.1.5 | MIT | yes | https://github.com/hyperium/http-body |
| httparse | 1.10.1 | MIT OR Apache-2.0 | yes | https://github.com/seanmonstar/httparse |
| hybrid-array | 0.4.15 | MIT OR Apache-2.0 | no | https://github.com/RustCrypto/hybrid-array |
| hyper | 1.13.0 | MIT | yes | https://github.com/hyperium/hyper |
| hyper-tls | 0.6.0 | MIT/Apache-2.0 | yes | https://github.com/hyperium/hyper-tls |
| hyper-util | 0.1.21 | MIT | yes | https://github.com/hyperium/hyper-util |
| iana-time-zone | 0.1.65 | MIT OR Apache-2.0 | no | https://github.com/strawlab/iana-time-zone |
| iana-time-zone-haiku | 0.1.2 | MIT OR Apache-2.0 | no | https://github.com/strawlab/iana-time-zone |
| icu_collections | 2.4.0 | Unicode-3.0 | yes | https://github.com/unicode-org/icu4x |
| icu_locale_core | 2.4.0 | Unicode-3.0 | yes | https://github.com/unicode-org/icu4x |
| icu_normalizer | 2.4.0 | Unicode-3.0 | yes | https://github.com/unicode-org/icu4x |
| icu_normalizer_data | 2.4.0 | Unicode-3.0 | yes | https://github.com/unicode-org/icu4x |
| icu_properties | 2.4.0 | Unicode-3.0 | yes | https://github.com/unicode-org/icu4x |
| icu_properties_data | 2.4.0 | Unicode-3.0 | yes | https://github.com/unicode-org/icu4x |
| icu_provider | 2.4.0 | Unicode-3.0 | yes | https://github.com/unicode-org/icu4x |
| idna | 1.1.0 | MIT OR Apache-2.0 | yes | https://github.com/servo/rust-url/ |
| idna_adapter | 1.2.2 | Apache-2.0 OR MIT | yes | https://github.com/hsivonen/idna_adapter |
| indexmap | 2.14.2 | Apache-2.0 OR MIT | yes | https://github.com/indexmap-rs/indexmap |
| inout | 0.1.4 | MIT OR Apache-2.0 | yes | https://github.com/RustCrypto/utils |
| ipnet | 2.12.3 | MIT OR Apache-2.0 | yes | https://github.com/krisprice/ipnet |
| itoa | 1.0.19 | MIT OR Apache-2.0 | yes | https://github.com/dtolnay/itoa |
| javascriptcore-rs | 2.1.0 | MIT | no | https://github.com/tauri-apps/javascriptcore-rs |
| javascriptcore-rs-sys | 2.1.0 | MIT | no | https://github.com/tauri-apps/javascriptcore-rs |
| jni | 0.21.1 | MIT/Apache-2.0 | no | https://github.com/jni-rs/jni-rs |
| jni-sys | 0.3.1 | MIT OR Apache-2.0 | no | https://github.com/jni-rs/jni-sys |
| jni-sys | 0.4.1 | MIT OR Apache-2.0 | no | https://github.com/jni-rs/jni-sys |
| jni-sys-macros | 0.4.1 | MIT OR Apache-2.0 | no | https://github.com/jni-rs/jni-sys |
| jobserver | 0.1.35 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/jobserver-rs |
| js-sys | 0.3.107 | MIT OR Apache-2.0 | no | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys |
| libc | 0.2.191 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/libc |
| libdbus-sys | 0.2.7 | Apache-2.0/MIT | no | https://github.com/diwic/dbus-rs |
| libloading | 0.8.9 | ISC | no | https://github.com/nagisa/rust_libloading/ |
| libredox | 0.1.25 | MIT | no | https://gitlab.redox-os.org/redox-os/libredox.git |
| linux-raw-sys | 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | no | https://github.com/sunfishcode/linux-raw-sys |
| litemap | 0.8.3 | Unicode-3.0 | yes | https://github.com/unicode-org/icu4x |
| lock_api | 0.4.14 | MIT OR Apache-2.0 | yes | https://github.com/Amanieu/parking_lot |
| log | 0.4.35 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/log |
| lzma-rs | 0.3.0 | MIT | yes | https://github.com/gendx/lzma-rs |
| lzma-sys | 0.1.20 | MIT/Apache-2.0 | yes | https://github.com/alexcrichton/xz2-rs |
| markup5ever | 0.40.0 | MIT OR Apache-2.0 | no | https://github.com/servo/html5ever |
| md-5 | 0.10.6 | MIT OR Apache-2.0 | yes | https://github.com/RustCrypto/hashes |
| memchr | 2.8.3 | Unlicense OR MIT | yes | https://github.com/BurntSushi/memchr |
| memoffset | 0.9.1 | MIT | no | https://github.com/Gilnaa/memoffset |
| miniz_oxide | 0.9.1 | MIT OR Zlib OR Apache-2.0 | yes | https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide |
| mio | 1.2.5 | MIT | yes | https://github.com/tokio-rs/mio |
| native-tls | 0.2.18 | MIT OR Apache-2.0 | yes | https://github.com/rust-native-tls/rust-native-tls |
| ndk | 0.9.0 | MIT OR Apache-2.0 | no | https://github.com/rust-mobile/ndk |
| ndk-context | 0.1.1 | MIT OR Apache-2.0 | no | https://github.com/rust-windowing/android-ndk-rs |
| ndk-sys | 0.6.0+11769913 | MIT OR Apache-2.0 | no | https://github.com/rust-mobile/ndk |
| new_debug_unreachable | 1.0.6 | MIT | no | https://github.com/mbrubeck/rust-debug-unreachable |
| num-conv | 0.2.2 | MIT OR Apache-2.0 | yes | https://github.com/jhpratt/num-conv |
| num-traits | 0.2.19 | MIT OR Apache-2.0 | yes | https://github.com/rust-num/num-traits |
| num_enum | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 | no | https://github.com/illicitonion/num_enum |
| num_enum_derive | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 | no | https://github.com/illicitonion/num_enum |
| objc2 | 0.6.5 | MIT | no | https://github.com/madsmtm/objc2 |
| objc2-app-kit | 0.3.2 | Zlib OR Apache-2.0 OR MIT | no | https://github.com/madsmtm/objc2 |
| objc2-cloud-kit | 0.3.2 | Zlib OR Apache-2.0 OR MIT | no | https://github.com/madsmtm/objc2 |
| objc2-core-data | 0.3.2 | Zlib OR Apache-2.0 OR MIT | no | https://github.com/madsmtm/objc2 |
| objc2-core-foundation | 0.3.2 | Zlib OR Apache-2.0 OR MIT | no | https://github.com/madsmtm/objc2 |
| objc2-core-graphics | 0.3.2 | Zlib OR Apache-2.0 OR MIT | no | https://github.com/madsmtm/objc2 |
| objc2-core-image | 0.3.2 | Zlib OR Apache-2.0 OR MIT | no | https://github.com/madsmtm/objc2 |
| objc2-core-location | 0.3.2 | Zlib OR Apache-2.0 OR MIT | no | https://github.com/madsmtm/objc2 |
| objc2-core-text | 0.3.2 | Zlib OR Apache-2.0 OR MIT | no | https://github.com/madsmtm/objc2 |
| objc2-encode | 4.1.0 | MIT | no | https://github.com/madsmtm/objc2 |
| objc2-exception-helper | 0.1.1 | Zlib OR Apache-2.0 OR MIT | no | https://github.com/madsmtm/objc2 |
| objc2-foundation | 0.3.2 | MIT | no | https://github.com/madsmtm/objc2 |
| objc2-io-surface | 0.3.2 | Zlib OR Apache-2.0 OR MIT | no | https://github.com/madsmtm/objc2 |
| objc2-quartz-core | 0.3.2 | Zlib OR Apache-2.0 OR MIT | no | https://github.com/madsmtm/objc2 |
| objc2-ui-kit | 0.3.2 | Zlib OR Apache-2.0 OR MIT | no | https://github.com/madsmtm/objc2 |
| objc2-uniform-type-identifiers | 0.3.2 | Zlib OR Apache-2.0 OR MIT | no | https://github.com/madsmtm/objc2 |
| objc2-user-notifications | 0.3.2 | Zlib OR Apache-2.0 OR MIT | no | https://github.com/madsmtm/objc2 |
| objc2-web-kit | 0.3.2 | Zlib OR Apache-2.0 OR MIT | no | https://github.com/madsmtm/objc2 |
| once_cell | 1.21.4 | MIT OR Apache-2.0 | yes | https://github.com/matklad/once_cell |
| openssl | 0.10.82 | Apache-2.0 | no | https://github.com/rust-openssl/rust-openssl |
| openssl-macros | 0.1.1 | MIT/Apache-2.0 | no |  |
| openssl-probe | 0.2.2 | MIT OR Apache-2.0 | no | https://github.com/rustls/openssl-probe |
| openssl-sys | 0.9.118 | MIT | no | https://github.com/rust-openssl/rust-openssl |
| option-ext | 0.2.0 | MPL-2.0 | no | https://github.com/soc/option-ext.git |
| pango | 0.22.9 | MIT | no | https://github.com/gtk-rs/gtk-rs-core |
| pango-sys | 0.22.11 | MIT | no | https://github.com/gtk-rs/gtk-rs-core |
| parking | 2.2.1 | Apache-2.0 OR MIT | no | https://github.com/smol-rs/parking |
| parking_lot | 0.12.5 | MIT OR Apache-2.0 | yes | https://github.com/Amanieu/parking_lot |
| parking_lot_core | 0.9.12 | MIT OR Apache-2.0 | yes | https://github.com/Amanieu/parking_lot |
| pbkdf2 | 0.12.2 | MIT OR Apache-2.0 | yes | https://github.com/RustCrypto/password-hashes/tree/master/pbkdf2 |
| percent-encoding | 2.3.2 | MIT OR Apache-2.0 | yes | https://github.com/servo/rust-url/ |
| phf | 0.14.0 | MIT | no | https://github.com/rust-phf/rust-phf |
| phf_codegen | 0.14.0 | MIT | no | https://github.com/rust-phf/rust-phf |
| phf_generator | 0.14.0 | MIT | no | https://github.com/rust-phf/rust-phf |
| phf_macros | 0.14.0 | MIT | no | https://github.com/rust-phf/rust-phf |
| phf_shared | 0.14.0 | MIT | no | https://github.com/rust-phf/rust-phf |
| pin-project-lite | 0.2.19 | Apache-2.0 OR MIT | yes | https://github.com/taiki-e/pin-project-lite |
| pkg-config | 0.3.34 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/pkg-config-rs |
| pollster | 1.0.3 | MIT OR Apache-2.0 | no | https://github.com/zesterer/pollster |
| potential_utf | 0.1.6 | Unicode-3.0 | yes | https://github.com/unicode-org/icu4x |
| powerfmt | 0.2.1 | MIT OR Apache-2.0 | yes | https://github.com/jhpratt/powerfmt |
| ppv-lite86 | 0.2.21 | MIT OR Apache-2.0 | yes | https://github.com/cryptocorrosion/cryptocorrosion |
| precomputed-hash | 0.1.1 | MIT | no | https://github.com/emilio/precomputed-hash |
| proc-macro-crate | 3.5.0 | MIT OR Apache-2.0 | no | https://github.com/bkchr/proc-macro-crate |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 | yes | https://github.com/dtolnay/proc-macro2 |
| quick-xml | 0.31.0 | MIT | yes | https://github.com/tafia/quick-xml |
| quick-xml | 0.41.0 | MIT | no | https://github.com/tafia/quick-xml |
| quote | 1.0.47 | MIT OR Apache-2.0 | yes | https://github.com/dtolnay/quote |
| r-efi | 5.3.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | no | https://github.com/r-efi/r-efi |
| r-efi | 6.0.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | no | https://github.com/r-efi/r-efi |
| rand | 0.8.8 | MIT OR Apache-2.0 | yes | https://github.com/rust-random/rand |
| rand_chacha | 0.3.1 | MIT OR Apache-2.0 | yes | https://github.com/rust-random/rand |
| rand_core | 0.6.4 | MIT OR Apache-2.0 | yes | https://github.com/rust-random/rand |
| raw-window-handle | 0.6.2 | MIT OR Apache-2.0 OR Zlib | yes | https://github.com/rust-windowing/raw-window-handle |
| redox_syscall | 0.5.18 | MIT | no | https://gitlab.redox-os.org/redox-os/syscall |
| redox_users | 0.5.3 | MIT | no | https://gitlab.redox-os.org/redox-os/users |
| regex | 1.13.2 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/regex |
| regex-automata | 0.4.19 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/regex |
| regex-syntax | 0.8.12 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/regex |
| reqwest | 0.12.28 | MIT OR Apache-2.0 | yes | https://github.com/seanmonstar/reqwest |
| rfd | 0.18.0 | MIT | yes | https://github.com/PolyMeilex/rfd |
| rustc-hash | 2.1.4 | Apache-2.0 OR MIT | no | https://github.com/rust-lang/rustc-hash |
| rustc_version | 0.4.1 | MIT OR Apache-2.0 | no | https://github.com/djc/rustc-version-rs |
| rustix | 1.1.6 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | no | https://github.com/bytecodealliance/rustix |
| rustls-pki-types | 1.16.0 | MIT OR Apache-2.0 | yes | https://github.com/rustls/pki-types |
| rustversion | 1.0.23 | MIT OR Apache-2.0 | no | https://github.com/dtolnay/rustversion |
| ryu | 1.0.23 | Apache-2.0 OR BSL-1.0 | yes | https://github.com/dtolnay/ryu |
| same-file | 1.0.6 | Unlicense/MIT | no | https://github.com/BurntSushi/same-file |
| schannel | 0.1.30 | MIT | yes | https://github.com/steffengy/schannel-rs |
| scoped-tls | 1.0.1 | MIT/Apache-2.0 | no | https://github.com/alexcrichton/scoped-tls |
| scopeguard | 1.2.0 | MIT OR Apache-2.0 | yes | https://github.com/bluss/scopeguard |
| security-framework | 3.7.0 | MIT OR Apache-2.0 | no | https://github.com/kornelski/rust-security-framework |
| security-framework-sys | 2.17.0 | MIT OR Apache-2.0 | no | https://github.com/kornelski/rust-security-framework |
| selectors | 0.41.0 | MPL-2.0 | no | https://github.com/servo/stylo |
| semver | 1.0.28 | MIT OR Apache-2.0 | no | https://github.com/dtolnay/semver |
| serde | 1.0.229 | MIT OR Apache-2.0 | yes | https://github.com/serde-rs/serde |
| serde_core | 1.0.229 | MIT OR Apache-2.0 | yes | https://github.com/serde-rs/serde |
| serde_derive | 1.0.229 | MIT OR Apache-2.0 | yes | https://github.com/serde-rs/serde |
| serde_json | 1.0.154 | MIT OR Apache-2.0 | yes | https://github.com/serde-rs/json |
| serde_spanned | 1.1.3 | MIT OR Apache-2.0 | yes | https://github.com/toml-rs/toml |
| serde_urlencoded | 0.7.1 | MIT/Apache-2.0 | yes | https://github.com/nox/serde_urlencoded |
| servo_arc | 0.5.0 | MIT OR Apache-2.0 | no | https://github.com/servo/stylo |
| sha1 | 0.10.7 | MIT OR Apache-2.0 | yes | https://github.com/RustCrypto/hashes |
| sha2 | 0.10.9 | MIT OR Apache-2.0 | yes | https://github.com/RustCrypto/hashes |
| sha2 | 0.11.3 | MIT OR Apache-2.0 | no | https://github.com/RustCrypto/hashes |
| shlex | 2.0.1 | MIT OR Apache-2.0 | yes | https://github.com/comex/rust-shlex |
| simd-adler32 | 0.3.10 | MIT | yes | https://github.com/mcountryman/simd-adler32 |
| siphasher | 1.0.4 | MIT OR Apache-2.0 | no | https://github.com/jedisct1/rust-siphash |
| slab | 0.4.12 | MIT | yes | https://github.com/tokio-rs/slab |
| smallvec | 1.16.6 | MIT OR Apache-2.0 | yes | https://github.com/smallvec/smallvec |
| socket2 | 0.6.5 | MIT OR Apache-2.0 | yes | https://github.com/rust-lang/socket2 |
| soup3 | 0.9.0 | MIT | no | https://gitlab.gnome.org/World/Rust/soup3-rs |
| soup3-sys | 0.9.0 | MIT | no | https://gitlab.gnome.org/World/Rust/soup3-rs |
| stable_deref_trait | 1.2.1 | MIT OR Apache-2.0 | yes | https://github.com/storyyeller/stable_deref_trait |
| string_cache | 0.11.0 | MIT OR Apache-2.0 | no | https://github.com/servo/string-cache |
| string_cache_codegen | 0.11.2 | MIT OR Apache-2.0 | no | https://github.com/servo/string-cache |
| subtle | 2.6.1 | BSD-3-Clause | yes | https://github.com/dalek-cryptography/subtle |
| syn | 2.0.119 | MIT OR Apache-2.0 | yes | https://github.com/dtolnay/syn |
| syn | 3.0.10 | MIT OR Apache-2.0 | yes | https://github.com/dtolnay/syn |
| sync_wrapper | 1.0.2 | Apache-2.0 | yes | https://github.com/Actyx/sync_wrapper |
| synstructure | 0.14.0 | MIT | yes | https://github.com/mystor/synstructure |
| system-deps | 7.0.8 | MIT OR Apache-2.0 | no | https://github.com/gdesmott/system-deps |
| system-deps | 9.0.1 | MIT OR Apache-2.0 | no | https://github.com/gdesmott/system-deps |
| tao | 0.38.0 | Apache-2.0 | yes | https://github.com/tauri-apps/tao |
| tao-macros | 0.1.4 | MIT OR Apache-2.0 | no | https://github.com/tauri-apps/tao |
| tar | 0.4.46 | MIT OR Apache-2.0 | yes | https://github.com/composefs/tar-rs |
| target-lexicon | 0.13.5 | Apache-2.0 WITH LLVM-exception | no | https://github.com/bytecodealliance/target-lexicon |
| tempfile | 3.27.0 | MIT OR Apache-2.0 | no | https://github.com/Stebalien/tempfile |
| tendril | 0.5.1 | MIT OR Apache-2.0 | no | https://github.com/servo/html5ever |
| thiserror | 1.0.69 | MIT OR Apache-2.0 | no | https://github.com/dtolnay/thiserror |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | yes | https://github.com/dtolnay/thiserror |
| thiserror-impl | 1.0.69 | MIT OR Apache-2.0 | no | https://github.com/dtolnay/thiserror |
| thiserror-impl | 2.0.21 | MIT OR Apache-2.0 | yes | https://github.com/dtolnay/thiserror |
| time | 0.3.55 | MIT OR Apache-2.0 | yes | https://github.com/time-rs/time |
| time-core | 0.1.9 | MIT OR Apache-2.0 | yes | https://github.com/time-rs/time |
| time-macros | 0.2.32 | MIT OR Apache-2.0 | yes | https://github.com/time-rs/time |
| tinystr | 0.8.5 | Unicode-3.0 | yes | https://github.com/unicode-org/icu4x |
| tokio | 1.54.1 | MIT | yes | https://github.com/tokio-rs/tokio |
| tokio-native-tls | 0.3.1 | MIT | yes | https://github.com/tokio-rs/tls |
| toml | 1.2.3+spec-1.1.0 | MIT OR Apache-2.0 | yes | https://github.com/toml-rs/toml |
| toml_datetime | 1.1.3+spec-1.1.0 | MIT OR Apache-2.0 | yes | https://github.com/toml-rs/toml |
| toml_edit | 0.25.21+spec-1.1.0 | MIT OR Apache-2.0 | no | https://github.com/toml-rs/toml |
| toml_parser | 1.1.7+spec-1.1.0 | MIT OR Apache-2.0 | yes | https://github.com/toml-rs/toml |
| toml_writer | 1.2.0+spec-1.1.0 | MIT OR Apache-2.0 | yes | https://github.com/toml-rs/toml |
| tower | 0.5.3 | MIT | yes | https://github.com/tower-rs/tower |
| tower-http | 0.6.11 | MIT | yes | https://github.com/tower-rs/tower-http |
| tower-layer | 0.3.3 | MIT | yes | https://github.com/tower-rs/tower |
| tower-service | 0.3.3 | MIT | yes | https://github.com/tower-rs/tower |
| tracing | 0.1.44 | MIT | yes | https://github.com/tokio-rs/tracing |
| tracing-core | 0.1.36 | MIT | yes | https://github.com/tokio-rs/tracing |
| try-lock | 0.2.5 | MIT | yes | https://github.com/seanmonstar/try-lock |
| typenum | 1.20.1 | MIT OR Apache-2.0 | yes | https://github.com/paholg/typenum |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | yes | https://github.com/dtolnay/unicode-ident |
| unicode-segmentation | 1.13.3 | MIT OR Apache-2.0 | yes | https://github.com/unicode-rs/unicode-segmentation |
| url | 2.5.9 | MIT OR Apache-2.0 | yes | https://github.com/servo/rust-url |
| utf8_iter | 1.1.0 | Apache-2.0 OR MIT | yes | https://github.com/hsivonen/utf8_iter |
| utf_types | 1.0.0 | Apache-2.0 OR MIT | yes | https://github.com/hsivonen/utf_types |
| uuid | 1.29.3 | Apache-2.0 OR MIT | yes | https://github.com/uuid-rs/uuid |
| vcpkg | 0.2.15 | MIT/Apache-2.0 | no | https://github.com/mcgoo/vcpkg-rs |
| version-compare | 0.2.1 | MIT | no | https://gitlab.com/timvisee/version-compare |
| version_check | 0.9.5 | MIT/Apache-2.0 | yes | https://github.com/SergioBenitez/version_check |
| walkdir | 2.5.1 | Unlicense/MIT | no | https://github.com/BurntSushi/walkdir |
| want | 0.3.2 | MIT | yes | https://github.com/seanmonstar/want |
| wasi | 0.11.1+wasi-snapshot-preview1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | no | https://github.com/bytecodealliance/wasi |
| wasip2 | 1.0.4+wasi-0.2.12 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | no | https://github.com/bytecodealliance/wasi-rs |
| wasm-bindgen | 0.2.130 | MIT OR Apache-2.0 | no | https://github.com/wasm-bindgen/wasm-bindgen |
| wasm-bindgen-futures | 0.4.80 | MIT OR Apache-2.0 | no | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/futures |
| wasm-bindgen-macro | 0.2.130 | MIT OR Apache-2.0 | no | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro |
| wasm-bindgen-macro-support | 0.2.130 | MIT OR Apache-2.0 | no | https://github.com/wasm-bindgen/wasm-bindgen/tree/main/crates/macro-support |
| wasm-bindgen-shared | 0.2.130 | MIT OR Apache-2.0 | no | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared |
| wayland-backend | 0.3.17 | MIT | no | https://github.com/smithay/wayland-rs |
| wayland-client | 0.31.15 | MIT | no | https://github.com/smithay/wayland-rs |
| wayland-protocols | 0.32.13 | MIT | no | https://github.com/smithay/wayland-rs |
| wayland-scanner | 0.31.11 | MIT | no | https://github.com/smithay/wayland-rs |
| wayland-sys | 0.31.11 | MIT | no | https://github.com/smithay/wayland-rs |
| web-sys | 0.3.107 | MIT OR Apache-2.0 | no | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/web-sys |
| web_atoms | 0.3.0 | MIT OR Apache-2.0 | no | https://github.com/servo/html5ever |
| webkit2gtk | 3.1.0 | MIT | no | https://github.com/tauri-apps/webkit2gtk-rs |
| webkit2gtk-sys | 3.1.0 | MIT | no | https://github.com/tauri-apps/webkit2gtk-rs |
| webview2-com | 0.39.1 | MIT | yes | https://github.com/wravery/webview2-rs |
| webview2-com-macros | 0.8.1 | MIT | yes | https://github.com/wravery/webview2-rs |
| webview2-com-sys | 0.39.1 | MIT | yes | https://github.com/wravery/webview2-rs |
| winapi | 0.3.9 | MIT/Apache-2.0 | no | https://github.com/retep998/winapi-rs |
| winapi-i686-pc-windows-gnu | 0.4.0 | MIT/Apache-2.0 | no | https://github.com/retep998/winapi-rs |
| winapi-util | 0.1.11 | Unlicense OR MIT | no | https://github.com/BurntSushi/winapi-util |
| winapi-x86_64-pc-windows-gnu | 0.4.0 | MIT/Apache-2.0 | no | https://github.com/retep998/winapi-rs |
| windows | 0.62.2 | MIT OR Apache-2.0 | yes | https://github.com/microsoft/windows-rs |
| windows-collections | 0.3.2 | MIT OR Apache-2.0 | yes | https://github.com/microsoft/windows-rs |
| windows-core | 0.62.2 | MIT OR Apache-2.0 | yes | https://github.com/microsoft/windows-rs |
| windows-future | 0.3.2 | MIT OR Apache-2.0 | yes | https://github.com/microsoft/windows-rs |
| windows-implement | 0.60.2 | MIT OR Apache-2.0 | yes | https://github.com/microsoft/windows-rs |
| windows-interface | 0.59.3 | MIT OR Apache-2.0 | yes | https://github.com/microsoft/windows-rs |
| windows-link | 0.2.1 | MIT OR Apache-2.0 | yes | https://github.com/microsoft/windows-rs |
| windows-numerics | 0.3.1 | MIT OR Apache-2.0 | yes | https://github.com/microsoft/windows-rs |
| windows-result | 0.4.1 | MIT OR Apache-2.0 | yes | https://github.com/microsoft/windows-rs |
| windows-strings | 0.5.1 | MIT OR Apache-2.0 | yes | https://github.com/microsoft/windows-rs |
| windows-sys | 0.45.0 | MIT OR Apache-2.0 | no | https://github.com/microsoft/windows-rs |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 | yes | https://github.com/microsoft/windows-rs |
| windows-targets | 0.42.2 | MIT OR Apache-2.0 | no | https://github.com/microsoft/windows-rs |
| windows-threading | 0.2.1 | MIT OR Apache-2.0 | yes | https://github.com/microsoft/windows-rs |
| windows-version | 0.1.7 | MIT OR Apache-2.0 | yes | https://github.com/microsoft/windows-rs |
| windows_aarch64_gnullvm | 0.42.2 | MIT OR Apache-2.0 | no | https://github.com/microsoft/windows-rs |
| windows_aarch64_msvc | 0.42.2 | MIT OR Apache-2.0 | no | https://github.com/microsoft/windows-rs |
| windows_i686_gnu | 0.42.2 | MIT OR Apache-2.0 | no | https://github.com/microsoft/windows-rs |
| windows_i686_msvc | 0.42.2 | MIT OR Apache-2.0 | no | https://github.com/microsoft/windows-rs |
| windows_x86_64_gnu | 0.42.2 | MIT OR Apache-2.0 | no | https://github.com/microsoft/windows-rs |
| windows_x86_64_gnullvm | 0.42.2 | MIT OR Apache-2.0 | no | https://github.com/microsoft/windows-rs |
| windows_x86_64_msvc | 0.42.2 | MIT OR Apache-2.0 | no | https://github.com/microsoft/windows-rs |
| winnow | 1.0.5 | MIT | yes | https://github.com/winnow-rs/winnow |
| wit-bindgen | 0.57.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | no | https://github.com/bytecodealliance/wit-bindgen |
| writeable | 0.6.4 | Unicode-3.0 | yes | https://github.com/unicode-org/icu4x |
| wry | 0.58.2 | Apache-2.0 OR MIT | yes | https://github.com/tauri-apps/wry |
| x11 | 2.21.0 | MIT | no | https://github.com/AltF02/x11-rs.git |
| x11-dl | 2.21.0 | MIT | no | https://github.com/AltF02/x11-rs.git |
| xattr | 1.7.0 | MIT OR Apache-2.0 | no | https://github.com/Stebalien/xattr |
| xz2 | 0.1.7 | MIT/Apache-2.0 | yes | https://github.com/alexcrichton/xz2-rs |
| yoke | 0.8.4 | Unicode-3.0 | yes | https://github.com/unicode-org/icu4x |
| yoke-derive | 0.8.4 | Unicode-3.0 | yes | https://github.com/unicode-org/icu4x |
| zerocopy | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT | yes | https://github.com/google/zerocopy |
| zerocopy-derive | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT | no | https://github.com/google/zerocopy |
| zerofrom | 0.1.8 | Unicode-3.0 | yes | https://github.com/unicode-org/icu4x |
| zerofrom-derive | 0.1.8 | Unicode-3.0 | yes | https://github.com/unicode-org/icu4x |
| zeroize | 1.9.2 | Apache-2.0 OR MIT | yes | https://github.com/RustCrypto/utils |
| zeroize_derive | 1.5.0 | Apache-2.0 OR MIT | yes | https://github.com/RustCrypto/utils |
| zerotrie | 0.2.5 | Unicode-3.0 | yes | https://github.com/unicode-org/icu4x |
| zerovec | 0.11.9 | Unicode-3.0 | yes | https://github.com/unicode-org/icu4x |
| zerovec-derive | 0.11.7 | Unicode-3.0 | yes | https://github.com/unicode-org/icu4x |
| zip | 2.6.1 | MIT | yes | https://github.com/zip-rs/zip2.git |
| zlib-rs | 0.6.9 | Zlib | yes | https://github.com/trifectatechfoundation/zlib-rs |
| zmij | 1.0.23 | MIT | yes | https://github.com/dtolnay/zmij |
| zopfli | 0.8.4 | Apache-2.0 | yes | https://github.com/zopfli-rs/zopfli |
| zstd | 0.13.6 | BSD-3-Clause | yes | https://github.com/gyscos/zstd-rs |
| zstd-safe | 7.4.2 | BSD-3-Clause | yes | https://github.com/gyscos/zstd-rs |
| zstd-sys | 2.2.0+zstd.1.6.0 | BSD-3-Clause AND BSD-2-Clause | yes | https://github.com/gyscos/zstd-rs |
