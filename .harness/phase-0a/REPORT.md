# Phase 0A 検証記録

実施日 2026-12-14（JST）。Phase 0A の成果物は [設計と移行順序](../../docs/phase-0a.md)、[RT API 対応表](../../docs/rt-api-mapping.md)、[実装チケット](../../docs/phase-0a-tickets.md)、[受入基準](../../docs/acceptance.md)。

## 固定対象

| 対象 | 識別子 |
|---|---|
| TsumeLab 基点 | `codex/phase0-rt-native` の `54fe85ef07f3f045b42e7daabb0108ed9c857e13` |
| 独立レビュー済み head | `8abe0859259d481c306e214123e2750766c2a40d` |
| RT | `17ade61bc1b1dff13c93f2fedb0d809b4a9820ef`。GitHub の `main`、調査用のクリーンなローカル checkout、TsumeLab の Cargo 宣言と lockfile が一致。 |
| 数学的仕様 | [Issue #222](https://github.com/attaka/rust-tsume/issues/222) の更新時刻 `2026-12-08T05:44:17Z`、本文 UTF-8 SHA-256 `c788b46e5bd0eb567eb1b95e3b017978092b1aedeb5be3588757740ec37bb2e9`、[結論コメント](https://github.com/attaka/rust-tsume/issues/222#issuecomment-7507361011)。 |

候補は隔離したローカル clone の `codex/phase-0a-review` に固定した。作業ツリーにも候補と同じ設計ファイルを保存した。対象は `README.md`、`AGENTS.md`、`docs/acceptance.md`、`docs/architecture.md`、`docs/roadmap.md`、`docs/rt-contract.md`、`docs/rt-api-mapping.md`、`docs/phase-0a.md`、`docs/phase-0a-tickets.md` の9ファイル。検査ログとレビュー記録は候補の外に保存した。

## 実行結果

実行環境は macOS 27.0.1 arm64、Rust/Cargo 1.100.1、Node.js 22.23.4、npm 10.9.9。[バージョン出力](logs/versions.log)

| コマンドまたは検証 | 結果 | 証跡 |
|---|---|---|
| `cargo test --locked --offline` | 合格。Rust 22件。 | [ログ](logs/cargo-test.log) |
| `npm test` | 合格。Rust 22件を再実行し、JavaScript 8件も合格。 | [ログ](logs/npm-test.log) |
| `cargo fmt --all -- --check` | 合格。出力なし。 | [ログ](logs/cargo-fmt.log) |
| `cargo clippy --locked --offline --all-targets -- -D warnings` | 終了コード101。`src/bin/verify.rs:81` の `manual_is_multiple_of`、`src/main.rs:143` と `src/analysis.rs:322` の `items_after_test_module`。基点でも同じ3件で失敗。 | [候補ログ](logs/cargo-clippy.log) ・ [基点ログ](logs/base-cargo-clippy.log) |
| `git diff HEAD^ HEAD --check`（固定候補）、`git diff --check`（作業ツリー） | 合格。`cmp` で作業ツリーの9ファイルが固定候補に一致することも確認した。 | [設計ファイルの SHA-256](logs/design-files.sha256) |
| 文書リンクの照合 | 合格。相対リンク、相対見出しアンカー、固定 RT のソースパスと行番号を確認した。 | [対応表の根拠一覧](../../docs/rt-api-mapping.md) |
| Phase 0B の実ブラウザー操作、画面・DOM 証跡 | 未実行。Phase 0A の差分は設計文書のみ。Phase 0B 向けの新規証跡はなし。 | [資産移行計画](../../docs/phase-0a.md#移行順序) |
| Phase 1 以降の証明書の生成・検証・破損試験と再現パッケージ | 未実行。現行 RT の型、公開入口、検証境界をコードで調査した。 | [RT API 対応表](../../docs/rt-api-mapping.md) |

## 独立レビュー

固定 RT のソースについて別セッションで先行監査を実施した。任意の既往履歴を入力する公開操作の不足、別 API として提供される強制詰み・有界反証・一般不詰の検証、汎用の独立検証フラグとして扱えない `EngineResult.verified`、証明内容やハッシュを持たない `CertificateRef` を確認した。

別セッションの審査担当が、固定候補 `397dd5c44198d82fb36f0058431dc09b58a337b6` を読み取り専用で審査した。Issue #222 を GitHub から再取得し、本文のハッシュ、既定と厳格の唯一性条件、長い別解の扱いを照合した。全10操作の実コード根拠、GUI 資産の継承と移行責務、チケットと受入条件、Phase 0B の開始ゲートはいずれも VERIFIED だった。

P2 の指摘1件に対応し、対応表の `EngineResult`・`solve_with_engine` と `sakui::analyze_line` のリンク先を修正した。同じ審査担当が修正版 `8abe0859259d481c306e214123e2750766c2a40d` の差分と参照先を再確認し、既存の判定を維持した。未解決の P0、P1、P2 はない。

設計と検証の条件 0A-1〜0A-4 は確認済み。0A-5 の RT 担当との契約合意と人間承認は未記録。Phase 0B は未着手。実装チケットは起票案として保存した。
