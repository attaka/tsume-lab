# Phase 0A 設計・移行判定

Phase 0A では [開発規約](../AGENTS.md)、[アーキテクチャ](architecture.md)、[RT 連携契約](rt-contract.md)、[ロードマップ](roadmap.md)、[受入基準](acceptance.md) を開発基準として採用する。Phase 0A の対象は設計と調査。資産移行と RT 接続のコード変更は人間承認後の Phase 0B 以降に行う。採用した資料には後続段階の要件も含まれるため、ここでは今回の依頼で許可された設計・調査だけを実施する。

TsumeLab の統合基点は現行 `codex/phase0-rt-native` の `54fe85ef07f3f045b42e7daabb0108ed9c857e13`。既存の RT 固定依存と盤面・手順表示を持つため、この基点からの最小差分を採る。調査 RT は `17ade61bc1b1dff13c93f2fedb0d809b4a9820ef`。[API 対応表](rt-api-mapping.md) の「不足」は [RT チケット案](phase-0a-tickets.md) に対応する。

数学的正本は [rust-tsume Issue #222](https://github.com/attaka/rust-tsume/issues/222)。Issue 本文は GitHub の JSON が返した本文を UTF-8 でハッシュ化した。版の識別子は更新時刻 `2026-12-08T05:44:17Z`、SHA-256 `c788b46e5bd0eb567eb1b95e3b017978092b1aedeb5be3588757740ec37bb2e9`。採用時は [結論コメント](https://github.com/attaka/rust-tsume/issues/222#issuecomment-7507361011) も参照する。Issue §1（初形・合法手・履歴）、§2（終端・値・境界）、§3（候補集合と同値、余詰等）、§4（無駄合・反復）、§5（証明限界・完全性）への追跡は [受入対応表](acceptance.md) に従う。唯一性は結論コメントの式と採用規約の適用条件をそのまま使い、UI の順位・代表手順・現在の RT の実装制約から新しい定義を導かない。解釈が未決の規約は結果を未確定として扱う。

## 連携境界

同一プロセスの Rust アダプターを RT 呼び出しの窓口にする。HTTP、JSON、ジョブ、保存、画面の責務は TsumeLab、合法性・履歴状態・遷移・探索・証明検査は RT。ブラウザーは RT が返すスナップショットを描画する。固定フィクスチャは出典を明記した画面試験で使う。

| 型・操作 | 0A で固定する運用 |
|---|---|
| 入力・局面 | `PositionInput { sfen: string, defenderHandMode: explicit｜complemented, initialHistory: { originSfen: string, moves: string[] }｜null }`。履歴は順序付きで、提供時は現在局面との一致と境界を RT が検証する。`null` は既往なしの要求。RT から返った `stateRef: string` は不透明なセッション内参照。UI は親参照から分岐し、元の参照を保持する。 |
| スナップショット | `normalizedSfen: string`、固定 9×9 の空値または `{ side, kind, promoted }`、双方の持駒の種類と個数、`sideToMove`、`check: boolean`、`terminal`、履歴識別情報、初形時のみ `validInit`。座標は SFEN 順で、上下表示は UI 側の射影。RT が返せない終端は `unknown`。 |
| 一覧・遷移 | `layer: L_basic｜L_shogi｜L0`、`complete: boolean`、`total: integer｜null`、`candidates[]`。候補は USI、階層ごとの所属、合駒属性、命題別結果、採否、理由・証拠参照。未取得は `unavailable`。適用は新スナップショットを返す。再生は初形を ply 0 とし、失敗した着手は 1 始まりの ply と診断を返す。 |
| 診断・能力 | 機械判定する `code`、表示用 `message`、該当時の `ply`。コードは `invalid_sfen`、`invalid_initial_position`、`invalid_history`、`invalid_usi`、`illegal_move`、`history_rejected`、`unknown_state_ref`、`unsupported_api`。RT のエラーを写像する。能力情報は完全 RT SHA、ビルドとロック識別子、操作・階層・履歴の対応、規約識別子と版、証明形式と版を持つ。 |
| 証拠と解析 | Phase 1 以降。対象命題、RT SHA・ビルド、対象局面・初期履歴・着手列、規約 ID/版・評価モデル・予算を同じ要求に結合する。規約例は `R0`。RT が適用可能と公表した組合せだけ選択可能にする。命題・出典・検証状態は別欄。証明参照は [連携契約 §5](rt-contract.md#5-再現パッケージ) に従い、結合先と内容のハッシュを確認し RT が証明を検証する。 |
| ジョブ・保存 | Phase 1 以降。サーバーがジョブ ID、進行状態、取消要求と終端を管理し、RT にノード・時間・メモリの適用可能な予算と取消を渡す。最終状態は一度だけ公開し、未対応の制御条件を診断する。UI は要求 ID・状態参照が一致する応答だけ反映する。保存は契約の版付き JSON と同梱証明を使用し、読込時は RT に再生・再検証を依頼する。旧形式は履歴資料として読める形で隔離する。 |

0A では上記の論理型と責務を固定する。構造体名、HTTP パス、シリアライズ詳細は、RT 側の公開型と照合する 0B のアダプター審査で固定する。

## 移行順序

| 順序 | 継承・処置 | 置換確認 |
|---|---|---|
| 1 局面アダプター | [src/validation.rs](../src/validation.rs) の RT への境界と [src/main.rs](../src/main.rs) の配信・配送を再利用。旧 `/api/validate` の初形と各手検査を新アダプターへ移し、全必須呼出の切替後に旧入口を削除。 | 初形と途中局面を区別。持駒両モード、合法階層、履歴違い、失敗 ply を RT と照合。 |
| 2 GUI・再生 | [index.html](../index.html)、[styles.css](../styles.css)、[app.js](../app.js) の盤面・持駒・向き・操作、手順・分岐・コメント UI を再利用。[src/analysis.rs](../src/analysis.rs) の盤面描画、探索手順と監査手順の分離、変化リンクを維持して DTO 入力へ変更。ブラウザーで `position.js` の SFEN 正規化・局面遷移・合法判定を使う経路を切替後に削除。 | 81 マス、RT スナップショット、選択 ply・分岐、エラー、通信障害、古い応答を E2E で確認。 |
| 3 コメント・履歴資産 | [feedback.js](../feedback.js) のコメントと選択 ply の UI を継承。復元時の JS 再生をやめ、RT 再生結果に対応する局面を開く。旧ログ・図・レポート・Python 比較は履歴として保存し、製品で公開する場合は出典を明示する。 | 不正入力・版不明・壊れた保存が現行結果に混入しないことを確認。 |
| 4 探索・証明経路 | 0B の通常導線とビルドから旧独自検査の経路を外す。[src/native.rs](../src/native.rs) の `PathAudit`、旧ネイティブ実行・検証バイナリーと [engine/](../engine/) の処理を製品要件に含めない。必要な数学機能は RT の課題に集約し、Phase 1 から公開 RT API に接続する。 | 本体の RT import をアダプターに限定し、旧独自探索・証明検査へ到達できないことを検査。 |

## 承認条件

| 条件 | Phase 0A 判定と証拠 |
|---|---|
| 0A-1 基準採用・正本固定 | 文書に反映。正本識別子は上記。 |
| 0A-2 現行 RT の調査・不足整理 | 実コードで照合し、全10操作の適用範囲と RT 担当課題を記録。 |
| 0A-3 移行・段階別の受入条件 | 上表、[チケット](phase-0a-tickets.md)、[受入基準](acceptance.md) に記録。 |
| 0A-4 固定候補 head の独立審査 | [Phase 0A 証跡](../.harness/phase-0a/) に結果を記録。 |
| 0A-5 RT 担当との契約合意・人間承認 | 承認待ち。連携担当との合意と人間承認を記録するまで 0B を開始しない。 |

Phase 0B の合格には固定 RT での全6操作と全 L0、z010・z086・z147 の実接続再生、初形・違法着手・既往履歴を含む回帰、コメント保存復元、実ブラウザー証跡、依存境界検査、独立審査と人間承認が必要。証明書付き解析、制限と取消の実行試験、作意・欠陥の評価は [段階別の受入基準](acceptance.md) に従う。現行コードのベースライン試験でこれらの合格を代替しない。
