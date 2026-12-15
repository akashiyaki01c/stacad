# stacad

鉄道構内配線定義システムの実装リポジトリ。

## 線形定義とPDF出力

`examples/station-yard.json` を PDF に変換する:

```bash
cargo run -- pdf examples/station-yard.json out/line.pdf
```

Typst ソースのみを出力する（PDF変換なし、デバッグ用）:

```bash
cargo run -- pdf examples/station-yard.json out/line.typ --typ-only
```

8番分岐器から8番分岐器へ合流する渡り線の例:

```bash
cargo run -- pdf examples/turnout-crossover.json out/crossover.pdf
```

PDF 化には `typst` CLI が必要。

```bash
brew install typst
```

出力には以下が含まれる:

- 線形（直線・円曲線・クロソイド緩和曲線）
- IP / TS / CS / CE / SP（BC / EC は緩和曲線なしの場合）
- 距離程ラベル
- 座標グリッド
- 縮尺

## テスト

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
```
