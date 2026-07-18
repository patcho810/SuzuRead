# Dictionary resources

SuzuRead does not bundle production dictionaries. The desktop backend downloads versioned resources
from the project's independent GitHub Release channel and stores them under the application data
directory.

## Package layout

Each ZIP contains these files at its root:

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

## Catalog

The mutable release tag `dictionary-catalog-v1` owns `catalog.json`. The file has this shape:

```json
{
  "schemaVersion": 1,
  "resources": [
    {
      "id": "ja-ipadic",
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

Copy the generated catalog entry into the catalog, validate it with the application test suite, then
replace the catalog release asset. Dictionary version releases are immutable; never replace an
existing versioned ZIP.
