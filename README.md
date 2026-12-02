Rector in Rust
==============

Rector in Rust fixes PHP code. It is a Rust port of reco, built on the [mago-syntax](https://crates.io/crates/mago-syntax) PHP parser.

```bash
rector run --rule finalize-classes-without-children,add-private-method-void-return-type src
```

```diff
-class Logger
+final class Logger
 {
-    private function record($message)
+    private function record($message): void
     {
         $this->messages[] = $message;
     }
 }
```

Install
-------

```bash
cargo install --git https://github.com/rectorphp/rector-in-rust
```

Usage
-----

```bash
rector run [--rule <name>[,<name>...]] [--dry-run] [--php-version 8.1] <path> ...
rector list-rules
```

- With no `--rule`, every rule runs.
- The PHP version is read from `composer.json` in the working directory (`require.php`, falling back to `config.platform.php`), unless `--php-version` is given. A rule needing a newer PHP version does nothing.
- `vendor/`, `node_modules/`, `var/`, `.git/` and `.idea/` are skipped. A file that does not parse is reported and left untouched.

How it works
------------

Every file is parsed with mago-syntax. Rules walk the tree and return byte-range edits instead of reprinting it, so whitespace, comments and formatting survive. Files are processed in parallel, in two passes: the first collects project-wide facts (which classes are extended or mocked), the second applies the rules.

Rules
-----

| Rule | Change |
|---|---|
| `array-long-to-short` | `array(1, 2)` => `[1, 2]` |
| `finalize-classes-without-children` | marks a class `final` when nothing in the scanned paths extends or mocks it, and it is not a Doctrine entity |
| `add-private-method-void-return-type` | adds `: void` to a private method that never returns a value, yields or always throws (PHP 7.1+) |

Development
-----------

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt
```

Each rule has fixtures in `tests/fixtures/<rule-name>/*.php.inc`: the input, then `-----` and the expected output. A fixture with no `-----` must stay unchanged.
