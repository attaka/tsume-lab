# tsume-lab

[設計と仕様の対応](docs/redesign.md) ・ [実作品の検証記録](docs/benchmark.md)

## 探索と再生

Apple Silicon での初回手順。Rust 1.87 以上、Python 3、Clang、make、Git を使う。
やねうら王は別プロセスで実行する。2026-12-14 に作成した
[GPLv3 の変更差分](engine/facts.patch) は USI に局面情報の出力だけを追加する。
[原著作権表示・ライセンス](https://github.com/yaneurao/YaneuraOu/blob/7db73805414fa3878da948d25e063c60781a3a42/LICENSE)
を保持し、ビルドしたバイナリは配布しない。

```sh
cargo build --locked --bin replay
git clone https://github.com/yaneurao/YaneuraOu.git target/ya
git -C target/ya checkout --detach 7db73805414fa3878da948d25e063c60781a3a42
git -C target/ya apply "$PWD/engine/facts.patch"
make -C target/ya/source -j4 normal YANEURAOU_EDITION=YANEURAOU_MATE_ENGINE TARGET_CPU=APPLEM1 COMPILER=clang++ EXTRA_CPPFLAGS=-DGPS_DFPN_RESEARCH_OPTIONS
python3 -B engine/analyze.py '9/9/3pp4/+r2k1p3/2L1+p4/2+R6/B8/B8/9 b 4g4s4n3l14p 1' --reference '7e7b+ 6d5d 7f5f'
python3 -B engine/test_analyze.py
```

初形（手数1、手番が攻方、履歴 h₀）だけを受け付ける。玉方持駒の全省略は rust-tsume が補完する。
比較手順は空白区切りの USI。各手の盤・持駒・候補・停止理由を表示し、`--json` で証拠を保存できる。
`--engine` で同じパッチを適用した実行ファイルを指定できる。テストでは環境変数 YA を使う。
`--depth 13 --nodes 100000 --tree 100000 --ms 1000` が既定。手数上限は13。
テストで生成する `target/reports/` は再実行ごとに更新される。

## 全着手1手モデルの認証

上記の target/ya から別の作業コピーを作る。未コミットの変更は clone に含まれないため、両方の差分を適用する。
[証拠出力の追加差分](engine/certificates.patch) も GPLv3。通常ビルドはそのまま残せる。

```sh
cargo build --locked --bins
git clone --local target/ya target/ya2
git -C target/ya2 checkout --detach 7db73805414fa3878da948d25e063c60781a3a42
git -C target/ya2 apply "$PWD/engine/facts.patch" "$PWD/engine/certificates.patch"
make -C target/ya2/source -j4 normal YANEURAOU_EDITION=YANEURAOU_MATE_ENGINE TARGET_CPU=APPLEM1 COMPILER=clang++ EXTRA_CPPFLAGS='-DGPS_DFPN_RESEARCH_OPTIONS -DGPS_DFPN_REFUTATION_STUDY'
python3 -B engine/test_certificate.py
python3 -B engine/analyze.py '9/9/3pp4/+r2k1p3/2L1+p4/2+R6/B8/B8/9 b 4g4s4n3l14p 1' --engine target/ya2/source/YaneuraOu-by-gcc --certify --reference '7e7b+ 6d5d 7f5f'
```

テストは target/certificates/ に盤面付きテキストと JSON を出力する。個別実行では `--json` を付ける。
`pv` は探索器の手順、`length_line` は複数手の最短性が認証された場合の手数最適な一例。
`reference` は比較用の入力手順。いずれも作意の認定を意味しない。探索制限は各問い合わせごとに適用する。

参照手順の玉方終端には、固定した rust-tsume の無駄合込み終端判定を使った比較を表示する。応手を除外するのは、やねうら王の全合法応手と照合し、各合駒に対する王手の捕獲と捕獲後の判定を確認できた場合。全着手1手モデルの認証と、仕様正本 [#222](https://github.com/attaka/rust-tsume/issues/222) の無駄合判定は別に記録する。

認証時の `proof.value` は [手数, 駒余りなら0、持駒なしなら1]。各局面の `optimal_known` は最善と証明した手、`optimal_pending` は所属未確定の手。集合全体が確定するまで `optimal_moves` は Unknown。
`optimal_lines_known` は確認できた本手順、`proof.main_line` はその一例。`optimal_lines` にはそれぞれの再生用局面を含む。`optimal_lines_complete` は全本手順の列挙完了を表し、作品の完全性は別に扱う。

## 既存の手入力用 Web アプリ

SFEN と USI を再生し、局面をメモ付きで保存できる。トップページの「作品の認証」から、保存済みの toybox_01、z076、z147 の探索・認証結果と応手ごとの証明境界を確認できる。画面用の JSON は上記の認証テストで生成する。

Rust 1.87 以上で、リポジトリのルートから起動します。初回は Cargo が `rust-tsume` などの依存関係を取得します。

```sh
cargo run --locked
```

ブラウザで [http://127.0.0.1:4173](http://127.0.0.1:4173) を開きます。

## 操作

1. SFEN と空白区切りの USI 着手を入力し、「読み込む」を押します。SFEN だけで初期局面を表示できます。
2. 「初期」「前の手」「次の手」「最終」か着手一覧で移動します。「コピー」で表示中の SFEN を取得できます。
3. 指摘内容を入力し、「現在の局面を JSON で保存」を押します。保存したファイルを選択して「復元する」を押すと、手順と表示手数、指摘内容を復元できます。

JSON には `appVersion`、`initialSfen`、`currentSfen`、USI 着手の配列 `moves`、表示手数 `ply`、`note` が入ります。`ply` は入力した初期局面からの着手数で、初期局面は 0 です。

## 動作確認

Node.js 22 以上も用意して `npm test` を実行すると、Rust と画面側のテストを実行できます。

画面の「サンプルを表示」で、次の SFEN と USI 着手を試せます。

```text
4k4/9/1p3s3/5P3/9/9/9/9/4K4 b - 1
4d4c+ 8c8d S*3c 5a4a
```

- 1 手目で先手の歩がと金になり、取った銀が先手の持駒に入ります。
- 3 手目で先手が 3 三に銀を打ち、持駒から銀が消えます。
- 4 手目の SFEN は `5k3/9/5+PS2/1p7/9/9/9/9/4K4 b - 5` です。任意の手で JSON を保存し、別の手に移動してから読み込むと、保存した局面へ戻ります。
- SFEN を `9/9 b - 1` にするか、手順の末尾に `invalid` を加えると、理由を表示し、直前の盤面を保ちます。
- 初手を `4d4b+` に置き換えると、rust-tsume の合法手に含まれていないと表示されます。「指摘の手へ」で該当の局面を確認できます。
- 最後まで再生できない入力では、再生エラーの理由と、それより前に見つかった最初の違反を表示します。盤面は直前に読み込んだ手順のままです。

## 合法性を確認する範囲

Rust のローカルサーバーが [rust-tsume](https://github.com/attaka/rust-tsume/tree/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef) の初期局面検査と合法手生成を呼び出します。駒の動きと経路、成り、持駒を打つ条件、二歩、王手放置、打ち歩詰めを確認します。

攻方の玉を省いた詰将棋図は、初期局面の手番が攻方である前提で読み込めます。守方の持駒も SFEN で指定します。千日手・連続王手の千日手、初期局面への到達可能性、全攻め手の王手、最終局面の詰みは未検証です。
