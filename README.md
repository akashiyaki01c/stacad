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
- START / END / IP / BTC / BCC / ECC / ETC（円曲線のみの場合は BCC / ECC）
- 分岐器の common / normal / reverse と分岐曲線
- 距離程ラベル
- 座標グリッド
- 縮尺

## IP列と分岐器の役割

- `Alignment.points` は実 IP のみを持ち、始点・終点は含まない。
- 駅構内では `StationYard::built_alignments()` が topology の両端 Edge / Node と分岐器幾何から始点・終点を導出する。PDF ではこれらを `START` / `END`、IP を `IPn` と表示する。
- 単独の `Alignment::build()` は互換のため従来どおり先頭・末尾を端点として扱うが、yard の描画・検証では使わない。
- 分岐器の `common` / `normal` / `reverse` は `Turnout::geometry()` が計算する。分岐器端点を IP 列に入れない。
- `examples/turnout-crossover.json` の渡り線は T1 の反位端 `(0, 0)` を始点、T2 の反位端 `(100, 6)` を終点とし、IP は両端の接線方向（交叉角 θ）上に対称に置いている。
- 分岐器は線形より後に描画されるため、オレンジ色の分岐曲線が本線に隠れない。

## テスト

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
```
