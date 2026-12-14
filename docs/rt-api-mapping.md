# RT 公開 API 対応表

2026-12-14 に GitHub の main とローカルの実コードを照合した。両者の完全 SHA は [`17ade61bc1b1dff13c93f2fedb0d809b4a9820ef`][rt]。TsumeLab の `Cargo.toml` と `Cargo.lock` も同じ SHA を指す。0A の調査基準はこの SHA とし、0B の最終採用 SHA は不足 API が揃った時点で改めて固定し、差分を審査する。「一部」は表に示す前提内で利用できる。「不足」は公開契約の一部に穴があることを示す。将来の実接続・性能・各作品の結果は未検証。

## 0B の操作

| 契約 | 確認した実コードと適用範囲 | 判定・不足 |
|---|---|---|
| `engine_info` | [analysis.rs L34][a] の `tool_commit` と `tool_version` はビルド時の識別情報。依存の完全 SHA はこの調査ではロックと GitHub でも照合 | 一部。ビルド成果物と SHA の結合を検証し、公開機能・規約・証明形式の対応版を RT の能力情報に結び付ける。RT-0A-03 |
| `open_position` | [board.rs L201/L456/L588][b] に `DefenderHandMode`、`validate_init`、`from_sfen_init`、`InitValidationError`。正規化は [`to_sfen`][bs] | 一部。持駒モードを明示し固定 SHA の初形検証を利用。任意の初期履歴の検証・状態への結合・復元が不足。RT-0A-01 |
| `inspect_position` | 公開 `Board` の駒、手番、持駒、玉位置を表示へ写像できる。[movegen.rs L360/L1402][m] に `in_check` と `is_mated` | 一部。履歴付き終端と原因を統合したスナップショットが不足。詰み判定を履歴終端や一般不詰に読み替えない。RT-0A-01 |
| `list_moves` | [movegen.rs L822/L1378/L1669][ml] に `evasion_moves`、`legal_moves`、`checking_moves`。合駒の分類も限定された生成器で利用可能。[full_domain.rs L125][fd] は深さ指定の列挙で起点履歴は空または root 訪問済み | 一部。各合法手階層、履歴を含む L0 と列挙完了、所属／除外の根拠を返す公開操作が不足。局面生成器の結果を履歴付き全 L0 に読み替えない。RT-0A-01/02 |
| `apply_move` | [board.rs L41/L1031][ba] の `Move::from_usi` と `Board::apply`。後者は着手を適用するプリミティブで、呼出側で手の妥当性が前提 | 一部。`Board::try_apply` は一般将棋の合法性を判定し、戻り値は `Option`。詰将棋の検査付き遷移、履歴更新・分岐、構造化診断が不足。RT-0A-01/02 |
| `replay` | [solver.rs L1173][pv] の `verify_pv_for` は対象手順の検査。[proof_history.rs L54/L233][ph] の証明手順検査は独立した用途で、公開起点規約は空または root のみ | 一部。任意の初期履歴、各局面の返却、初形と途中局面の検査、初回失敗位置を束ねる公開操作が不足。RT-0A-01/02 |

## Phase 1〜3 の操作・証拠

| 契約 | 確認した実コードと適用範囲 | 判定・不足 |
|---|---|---|
| `analyze` | [engine.rs L70–95][e] の `EngineResult`／`solve_with_engine`、[`shortest::minimize_strict_mate_controlled`][sh]、[`sakui::analyze_line`][sa]、[nominal_oracle.rs L1166][n]。入口ごとに対象命題・設定・探索範囲が異なる | 一部。分析目的と履歴、規約、実行予算、停止理由、証拠を統一的に結合する公開契約が不足。RT-0A-04/05/06 |
| `inspect_candidates` | [derive.rs][d]、[sakui.rs L1410/L1727][s]、[check.rs L253][c] に作意候補・列挙・部分的な欠陥検査。合駒・規約は [convention.rs][cv] と [mudaai.rs][mu] に個別のモデル・判定 | 一部。全候補の列挙完了、各枝の上下界・証拠・採否理由、作品評価・同値・欠陥の規約別適用条件をまとめる公開契約が不足。RT-0A-05/06 |
| `verify_certificate` | 詰み上界の戦略 `ProofDag` と検査は [proof.rs L605/L1694/L2116][p]、起点制限つき履歴検査は [proof_history.rs][ph]。有界否定の `BoundedDisproofCertificate`／`verify_bounded_disproof_certificate` は [shortest.rs L374/L469][bd]。一般不詰の防御戦略 `DisproofCertificate`／`verify_disproof_certificate` と抽出は [tt_dfpn.rs L1052/L1136/L1570][dd]（通常の `EngineResult` に一般不詰証明書は付かない）。`ShortestOutcome` の `ExactMinimal` には有界下界証明書フィールドがない。[shortest.rs L766][so] | 一部。形式・版・対象命題・局面履歴・規約を結合した独立検査入口と、運用できる証明の生成／返却が不足。別モデル間の境界を合成しない。RT-0A-04/05/06 |
| `cancel` | [control.rs L27][ct] の `Control` に予算・取消を伝える協調停止部品 | 一部。目的別の予算・制御対応と終了理由の契約が不足。ジョブ参照・状態管理・通知は TsumeLab が担当。RT-0A-05、LAB-007 |

### 読み替え禁止

`verify_pv_for` が通った手順は合法な詰み手順として扱う。`EngineResult.verified` の設定は合否と実行モードで異なり、独立した証明書検査の共通指標には使えない。とくに `proof_only` は DAG の組立てを省略する。`proven_bound` が返った場合は当該探索の強制詰み上界として出典とともに扱う。有限手での否定と一般不詰は別命題。手数の一致を確定するには同じ評価モデル・規約・履歴で両境界が独立に裏付けられることが条件。1枝の証拠、候補の部分列挙、作意候補の順位から全最善手集合・唯一性・完全性を確定しない。未対応の形式や規約は `unsupported`、有効な証拠が足りない命題は `unknown` にする。

[rt]: https://github.com/attaka/rust-tsume/tree/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef
[a]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/analysis.rs#L34
[b]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/board.rs#L588
[bs]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/board.rs#L775
[m]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/movegen.rs#L1402
[ml]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/movegen.rs#L1378
[fd]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/full_domain.rs#L125
[ba]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/board.rs#L1031
[pv]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/solver.rs#L1173
[ph]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/proof_history.rs#L233
[e]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/engine.rs#L70-L95
[sh]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/shortest.rs#L2406
[s]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/sakui.rs#L1410
[sa]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/sakui.rs#L1714
[n]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/nominal_oracle.rs#L1166
[d]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/derive.rs
[c]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/check.rs#L253
[cv]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/convention.rs
[mu]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/mudaai.rs
[p]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/proof.rs#L1694
[bd]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/shortest.rs#L469
[dd]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/tt_dfpn.rs#L1136
[so]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/shortest.rs#L766
[ct]: https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/control.rs#L27
