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
- START / END / IP / TS / CS / CE / SP（BC / EC は緩和曲線なしの場合）
- 分岐器の common / normal / reverse と分岐曲線
- 距離程ラベル
- 座標グリッド
- 縮尺

## IP列と分岐器の役割

- `Alignment.points[0]` は始点、`Alignment.points[n-1]` は終点であり、交会点（IP）ではない。PDF では `START` / `END` と表示する。
- 分岐器の `common` / `normal` / `reverse` は `Turnout::geometry()` が計算する。分岐器端点を IP 列に入れない。
- `examples/turnout-crossover.json` の渡り線は T1 の反位端を始点とし、最初の実 IP を分岐曲線の外側（`x = 40`）に置いている。
- 分岐器は線形より後に描画されるため、オレンジ色の分岐曲線が本線に隠れない。

## テスト

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
```
