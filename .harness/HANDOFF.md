# 再開点

git status --short --branch と STATE.json の head を比較。記録以降に実装差分があれば該当検証を再実行する。実測条件は EVIDENCE.md を参照。RT の固定を変更せず、旧実測は比較用に保持する。安宅さんの承認まで Phase 1、push、merge は行わない。

STATE.json の head は検査した最終実装コミットを表す。以後の画面・記録のみのコミットは git log と git diff <head>..HEAD --stat で確認する。GUI は cargo run --locked --release --bin tsume-lab で起動し、http://127.0.0.1:4173/native に実測記録の SFEN を入力する。手駒は両者とも明示する。

次回の検討候補は z147 の全経路検査の完了条件、検査可能な否定証明、初期履歴の受け渡し。予算超過の結果を証明に格上げしない。
