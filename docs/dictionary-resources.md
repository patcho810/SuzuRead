# Dictionary resources

SuzuRead does not bundle production dictionaries. The desktop backend downloads versioned resources
from the project's independent GitHub Release channel and stores them under the application data
directory.

English word boundaries are built in. ECDICT is now available as a local ZIP resource using the
same managed resource store, installation validation, rollback and removal. Use Settings →
语言资源 → 安装本地 ECDICT 词典包. The first English artifact has 770,611 entries and has passed a
real install/reopen/offline golden test; it has **not** been published to an online release/catalog.
See [the ECDICT builder](../tools/ecdict-pack/README.md) for the pinned source, license, checksum
and reproduction command. English ZIPs contain `ecdict.sqlite3`, `SOURCE.json`, and `LICENSE.txt`.

`get_language_capabilities` reports tokenizer and lexicon separately. Manual lookup does not
require tokenization. Lookup returns the dictionary source and distinguishes absent words,
missing dictionaries, unsupported languages and runtime failures; dictionary output and AI
output are displayed separately.

## Package layout

Tokenizer ZIPs contain these files at their root:

```text
char_def.bin
dict.da
dict.vals
dict.words
dict.wordsidx
matrix.mtx
unk.bin
LICENSE.txt
```

Build a release artifact from an already compiled Lindera dictionary directory:

```powershell
cargo run -p dictionary-pack -- <dictionary-dir> <metadata.json> <output-dir>
```

`metadata.json` supplies the resource identity, immutable release URL, version, and license fields.
The command writes the ZIP plus `catalog-entry.json` with computed sizes and SHA-256.

The packer now loads the compiled IPAdic directory and runs release golden cases before writing the
archive. A package is rejected when token fields, UTF-16 offsets, supplementary-plane characters, or
whitespace behavior differ from the application contract.

Verify the exact ZIP downloaded from GitHub before activating it in the catalog:

```powershell
cargo run -p dictionary-pack -- --verify <released.zip>
```

## JMdict lexicon package

JMdict is a separate `lexicon` resource. IPAdic identifies word boundaries and morphology; JMdict
provides offline meanings. Download the official multilingual snapshot from
`https://www.edrdg.org/pub/Nihongo/JMdict.gz`, record its SHA-256, and provide the EDRDG attribution
and license as a plain UTF-8 `LICENSE.txt`.

```powershell
cargo run -p jmdict-pack -- <JMdict.gz> <LICENSE.txt> <metadata.json> <output-dir>
```

The generated ZIP contains exactly:

```text
jmdict.sqlite3
LICENSE.txt
SOURCE.json
```

`metadata.json` uses the normal release identity fields plus `sourceUrl`, `sourceSha256`, and
`sourceDate`. JMdict versions use the snapshot date plus a packaging revision, for example
`20260718.1`. The builder creates a deterministic lookup schema, runs SQLite `quick_check`, and
writes a `kind: "lexicon"` catalog entry.

After extracting the generated ZIP, run the application lookup golden against the exact release
directory:

```powershell
$env:SUZUREAD_JMDICT_DIR = "<extracted-release-directory>"
cargo test -p suzuread released_jmdict_golden_lookup -- --ignored
```

## Catalog

The mutable release tag `dictionary-catalog-v1` owns `catalog.json`. The file has this shape:

```json
{
  "schemaVersion": 1,
  "resources": [
    {
      "id": "ja-ipadic",
      "kind": "tokenizer",
      "language": "ja",
      "displayName": "日本語 IPAdic",
      "engine": "lindera-ipadic",
      "version": "2.7.0-20070801.1",
      "archiveUrl": "https://github.com/patcho810/SuzuRead/releases/download/dictionary-ja-ipadic-2.7.0-20070801.1/ja-ipadic-2.7.0-20070801.1.zip",
      "archiveSha256": "<64 lowercase hex characters>",
      "archiveBytes": 0,
      "installedBytes": 0,
      "licenseName": "IPAdic License",
      "licenseUrl": "https://github.com/patcho810/SuzuRead/releases/download/dictionary-ja-ipadic-2.7.0-20070801.1/LICENSE.txt"
    }
  ]
}
```

The same catalog can contain one tokenizer and one lexicon for a language. A JMdict entry uses
`id: "ja-jmdict"`, `kind: "lexicon"`, and `engine: "jmdict-sqlite"`. Older IPAdic catalog entries
without `kind` remain compatible and are interpreted as tokenizer resources.

Copy the generated catalog entry into the catalog, validate it with the application test suite, then
replace the catalog release asset. Dictionary version releases are immutable; never replace an
existing versioned ZIP.
