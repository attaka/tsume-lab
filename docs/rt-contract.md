# RT 連携契約 v0.1（Phase 0A 基準）

この文書は TsumeLab 側の要求契約。操作名は概念名であり、RT の公開型・採否は固定 SHA の [API 対応表](rt-api-mapping.md) で確認する。TsumeLab の DTO と接続の範囲は [Phase 0A 設計](phase-0a.md) に定める。

## 1. 操作契約

| 操作（概念名） | 入力 | 出力 | 段階 |
|---|---|---|---|
| engine_info | — | RT SHA、ビルド、機能、規約と証明書の対応版 | 0B |
| open_position | SFEN、玉方持駒モード、初期履歴 | 正規化局面、ValidInit、状態参照、診断 | 0B |
| inspect_position | 状態参照 | 盤面 DTO、手番、持駒、王手、終端・履歴情報 | 0B |
| list_moves | 状態参照、合法手階層 | 全候補、各階層への所属、列挙完了、取得可能な根拠 | 0B |
| apply_move | 状態参照、USI 着手 | RT による遷移、正規化 SFEN、履歴、エラー | 0B |
| replay | 根局面、初期履歴、USI 着手列 | 各局面、失敗位置、履歴検査結果 | 0B |
| analyze | 状態参照、解析目的、規約、予算 | ジョブ参照、進捗、命題別結果、証明書参照 | 1〜3 |
| inspect_candidates | 解析参照、局面参照 | 候補ごとの事実、境界、採否理由、証拠、列挙状態 | 1〜3 |
| verify_certificate | 証明書、対象命題、局面・履歴・規約 | RT による検証結果と診断 | 1〜3 |
| cancel | ジョブ参照 | 取消要求と最終状態 | 1 |

局面を直接変更せず分岐可能な状態参照を返す設計を推奨する。状態参照には局面と履歴の文脈を結合する。同一 SFEN でも異なる履歴を同一の解析結果に混ぜない。参照はセッション内の識別子であり、再現には SFEN と履歴を保存する。

初形検証と途中局面検証は別操作・別判定。ValidInit は初形に適用する（攻方番、玉方玉への王手がない等）。途中の玉方番を初形条件で拒否しない。玉方持駒省略モードと明示モードは入力に明記し、RT の補完結果を表示する。

## 2. 状態・候補 DTO

以下のフィールドは論理契約。JSON の詳細・Rust 型・HTTP パスは契約レビューで固定する。

| 型 | 必須の意味 |
|---|---|
| PositionInput | sfen、defenderHandMode、initialHistory（順序付き・起点を明示） |
| PositionSnapshot | stateRef、normalizedSfen、9×9 board、双方の hands、sideToMove、check、terminal、初形検証結果（該当時） |
| MoveCandidate | usi、合法手階層の所属、合駒属性（対応時）、命題別結果、採否状態、理由コード、証拠参照 |
| MoveList | 対象 stateRef、合法手階層、全件数（判明時）、列挙完了フラグ、候補リスト |
| AnalysisConfig | 解析目的、評価モデル、規約識別子・版、無駄合モデル、同値規約、初期履歴と反復条件、予算、RT 固定版 |

候補の合法性と作意上の採否は別項目。L_shogi に属しても L0 に属さない場合がある。RT が返せない理由は `unavailable` 等で明示し、UI が理由を逆算・捏造しない。

## 3. 命題別結果と証明境界

各命題は対象（局面・着手・手順・規約）、主張内容、状態、理由、証拠参照を持つ。

| 属性 | 値・意味 |
|---|---|
| truthStatus | `proven` / `disproven` / `unknown`（対象命題に対する状態） |
| origin | `rt_execution` / `fixture` / `external_comparison` |
| verificationStatus | `verified` / `unverified` / `invalid` / `unsupported` / `not_applicable` |
| unknownReason | `budget_exhausted` / `cancelled` / `unsupported_api` / `unresolved_rule` / `incomplete_enumeration` / `insufficient_evidence` 等 |

`origin` は証明状態と独立。固定データは検証済み風の表示をしても実 RT 証明にはならない。RT の主張と証明書の独立検証結果も別欄にする。無効な証明書を根拠に確定表示してはならない。

命題の例：`force_mate`、`mate_within(k)`、`counted_plies_equals(n)`、`value_equals(n,b)`、`move_optimal(m)`、`all_optimal_moves_enumerated`、`futile_interposition(m,rule)`、`work_complete(rule,alpha)`。手数確定・評価値確定・完全性は独立命題。`mate_within(k)` の否定が `force_mate` の否定に変換されることは禁止。

計上手数の上下界と評価値の上下界は別に保持する。値はタグ付き（有限値、∞、未取得）とし、`null` を ∞ の代用にしない。上下界の一致で確定を主張する場合も、それぞれの境界の根拠・適用モデル・履歴の一致が必要。有限上界のみなら詰みの存在と手数上限を表示し、最短確定とはしない。

完全性の判定は完全／不完全／未確定という専用の結果型を設け、RT が返す欠陥証拠と必要な未証明事項を保持する。検出事実と規約上の欠陥を混同しない。複数の分類を UI 側で単一の完全性に勝手に集約しない。

## 4. 解析目的・予算

少なくとも以下の入口を区別する（Issue #222 §5、#221）。

- `solve`：解題。高速な候補手順取得を許すが、証明済みと候補を区別する。
- `verify`：完全性未知の作品に対する検証。必要命題を明示し、未確定を許容する。

ノード上限・時間上限・メモリ/TT 設定・実着手深さ・並列度等は RT が実際に対応する項目を記録する。計上手数上限と実着手深さを区別する。解析ジョブの状態（queued/running/completed/cancelled/failed）と数学的結果は別物。取消・期限を後続の候補分類や証明検証にも伝播させるか、別予算なら別ジョブとして記録する。進捗イベントは最終証明に昇格させない。

## 5. 再現パッケージ

保存単位は 1 つの解析・フィードバック記録。JSON と、必要に応じ別ファイルの証明書から構成する。以下は未実装の構造例であり、実解析結果ではない。

```json
{
  "schemaVersion": 1,
  "appVersion": "example-only",
  "origin": "fixture",
  "engine": null,
  "spec": {
    "issueUrl": "https://github.com/attaka/rust-tsume/issues/222",
    "revisionDigest": null
  },
  "input": {
    "sfen": null,
    "defenderHandMode": "explicit",
    "initialHistory": [],
    "moves": [],
    "selectedPly": 0
  },
  "config": {
    "purpose": "verify",
    "evaluationModel": "basic",
    "convention": "R0",
    "ruleVersion": null,
    "futileInterpositionModel": "none",
    "repetitionCount": 4,
    "budget": null
  },
  "results": [],
  "certificates": [],
  "feedback": {
    "note": "",
    "expected": "",
    "actual": "",
    "stateRef": null
  }
}
```

`rt_execution` の受入対象記録では、engine に RT の完全 SHA、ビルド情報、依存ロック/関連ビルド設定を保存する。spec の本文スナップショットまたは安定した改訂識別子とハッシュ、規約版、初期履歴、正規化 SFEN、実解析条件を必須とする。例の null は未取得を表すだけで、実 RT 記録の必須項目を免除しない。

証明書の記録には形式・版、対象命題、RT SHA、局面/履歴/規約の識別子、内容または同梱ファイルへの参照、SHA-256、検証結果を持たせる。ハッシュ一致は内容の数学的正しさの証明ではない。RT で再検証する。

旧形式は明示的な移行処理または読み取り専用扱いとし、証拠欠落を補完したふりをしない。未知の schemaVersion、破損、証明書欠落、SHA 不一致は診断を返し、現行解析へ混入させない。JSON から任意コード実行やネットワークアクセスを行わない。

再現可能とは同じ入力・規約・RT・条件を再実行できること。時間制限や並列探索で同一結果が保証されない場合はその差を記録する。証明書の検証は探索再実行と別に行えることが望ましい。

## 6. RT と合意する事項

履歴付き状態操作、詰将棋の合法手階層と診断、RT 機能宣言、証明書の形式・検証入口、候補・予算・取消、規約付き評価の公開インターフェースは [RT 側チケット](phase-0a-tickets.md#rt-側) で管理する。未合意の RT 固有型やエラーコードはそこで確定する。フィクスチャは TsumeLab の表示・保存の試験に使用できる。
