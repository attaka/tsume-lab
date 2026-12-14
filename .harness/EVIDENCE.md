# Phase 0 検証記録

- 復元基点は 7552e3e3f953e50ea6e296d217585036dd8852fa。旧構成・テスト・実測記録を保持。未追跡だった src/lib.rs、src/native.rs、src/bin/rt-native.rs を引き継いだ。
- [仕様正本](https://github.com/attaka/rust-tsume/issues/222) は本文とコメント7件を照合。再取得は gh api repos/attaka/rust-tsume/issues/222 および末尾に /comments を付けたもの。照合先は [API表](../docs/rt-api-mapping.md) と [契約](../docs/proof-contract.md)。
- b517a8f142990255cfe5d8ff453d70f41e3ec286 のアダプターでの [実測、再現コマンド](../docs/phase0-results.md) と [未加工の各レポート](../docs/phase0-results.json)。ビルド・単体・CLIは logs/verify-release-build.log と logs/verify-cargo-test.log。z147 は標準の履歴検査節点上限、追加検査の期限到達ともに Unknown。
- GUI編集中に整形差分を検出。最終検査は統合後のログを参照。
- 独立レビューで変化リンク先の重複、追加テストで存在しない駒を動かす panic を検出。探索・代表線・応手別に ID を分け、合法なテスト局面に修正した。未検査 PV の不正手は盤面適用前に停止する。
- 修正後の npm test は Rust 22件、Node 8件成功、失敗・スキップなし。cargo check --all-targets --offline --locked と cargo fmt --check も終了コード0。最終ログは logs/qa-final-*。verify-fmt.log は編集中の差分位置のみ。
- 独立した Luna が修正後に cargo test --offline --locked --bin tsume-lab を実行し10件合格。#222 §4 の F_rep 式と契約、全枝検査の照合は VERIFIED。反復局面自体の手番を限定せず、区間中の玉方手番は常に王手を受けることを確認。RT の合法手生成自体の独立証明は対象外。
- Issue 本文の updated_at は 2026-12-08T05:44:17Z、本文 UTF-8 の SHA-256 は c788b46e5bd0eb567eb1b95e3b017978092b1aedeb5be3588757740ec37bb2e9。実装・設計レビューの対象は 6b9bdf31329cf295d129d9d9970a18d35f7d99e5 まで。以後に別途出現した設計文書変更は対象外。照合した版の取得には git show 6b9bdf3:docs/rt-api-mapping.md と git show 6b9bdf3:docs/architecture.md を使う。
- [操作画面](../docs/phase0-gui.png) は PORT=43819 target/debug/tsume-lab と専用プロファイルの Chrome --headless --window-size=1040,1900 で /native?sfen= に toybox_01 を入力。初形81マス、両持駒、1手目、強制詰みと未確定項目を目視確認。初回の誤ったウィンドウ撮影は差替済み。release GUI は撮影時に未ビルドであり画面の時間は release CLI の実測とは別。
