# 固定 RT API 対応

参照版は [`17ade61bc1b1dff13c93f2fedb0d809b4a9820ef`](https://github.com/attaka/rust-tsume/tree/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef)。以下は同版のソース本文・コメントと `src/native.rs` / CLI / GUI の呼出しを照合した対応である。

|機能|固定版の実装|Phase 0での利用と選択理由|
|---|---|---|
|初形・持駒|[`src/board.rs`](https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/board.rs) `Board::from_sfen_init`, `DefenderHandMode`|SFEN初形を生成。GUIは明示モード、CLIの `--complement` のみ補完モード|
|DFPN探索|[`src/dfpn.rs`](https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/dfpn.rs) `DfpnSolver`, `DfpnResult`, `SolveMode`|`ProofDagOnly`。コメント上、ProofDag抽出・独立検査を行い、`refine_mate` による最短詰み確認と無駄合後処理は行わない|
|TT|同 `dfpn.rs` の `set_use_tt_engine`, `set_tt_mb`|探索器内部の高速化として有効化。TT値やノードを証明の代用にしない。検査対象は抽出ProofDag|
|持駒支配|[`src/proof.rs`](https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/proof.rs) `StrictHandEnvelope` と strict 検査内部|固定版のstrict検査がサウンドな持駒範囲共有を内部処理する。型は `pub(crate)` なのでadapterから直接利用しない|
|証明取得|`DfpnSolver::last_proof_dag`、`ProofDag`（同 `dfpn.rs` / `proof.rs`）|探索がMateのときDAGを取得。NoMateを裏付ける否定証明APIはadapterで利用していない|
|独立検査|`verify_proof_dag_strict(board, dag, attacker, ctl)` → `Result<Option<VerifiedProof>, StopReason>`（`proof.rs`）|合法性・被覆を再検査してPV、上界、検査節点数を得る。`None`、停止、拒否は成功扱いしない|
|統合検査・索引|`verify_and_index_proof_dag_strict`（同 `proof.rs`）|コメント上、strict検査・PV/上界抽出・内部ヒント索引を1回で行う。しかし関数は `pub(crate)` で外部クレートのPhase 0 adapterから呼べない。公開strict APIを使い、独自の経路監査を続ける|
|着手再生・制限|[`src/movegen.rs`](https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/movegen.rs)、[`src/control.rs`](https://github.com/attaka/rust-tsume/blob/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef/src/control.rs)|DAG経路検査・反復監査、および検査時間/節点制限に使用|

## 今後の不足

1. **履歴入力**: 継続局面の初期履歴を受け取り継承する公開APIが必要。現在のモデルは `h₀=[s₀]`。
2. **否定証明**: `NoMate` を独立検査できる証明形式とAPIが必要。
3. **合法手階層の独立照合**: #222 §1 の `L_basic` と打歩詰候補除外前の集合を照合する入口が必要。
4. **最短性・作意分類**: `ProofDagOnly` では最短確認をしない。#222 §2 の値確定、§3 の作意・変化分類・余詰判定は別の検査契約が必要。
5. **検査証跡の公開構造**: adapterは検査済DAGを再走査し、画面には代表線上の全玉方応手と各枝の上界を出す。将来はこの出力を公開APIで構造化し、全枝監査と代表線表示の範囲を明示できるとよい。

これらはPhase 0 の三作品 (`toybox_01`、`z076`、`z147`) の比較・回帰・独立レビューを終えてから個別に設計する。
