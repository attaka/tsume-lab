Phase 0 / #222 §2 / base 54fe85ef07f3f045b42e7daabb0108ed9c857e13
Space に保存済み RT 探索の再生を追加。旧比較は保存。探索・証明契約は変更せず、新規 SFEN のサーバー実行なし。固定 JSON と RT の合法手照合、狭幅ブラウザ操作、保存先の再読を行う。

完了。RT 17ade61bc1b1dff13c93f2fedb0d809b4a9820ef。docs/phase0-results.json の保存値を使用。全着手1手。toybox_01 は3手以内、z076 は9手以内、z147 は探索PV29手で証明 Unknown。最短・作意・無駄合除外の認証なし。
- cargo run --quiet --example space --offline --locked > target/space.html
- cargo test --example space --offline --locked で5件成功。独立レビュー spaceaudit も5件成功、重大指摘なし。今回は探索と証明の再計算なし。
- node target/check-space.cjs（一時検査用）で Chrome 355px、全3作品の81マス、次手・末尾、横幅を確認。docs/phase0-space.png は z076 初手後の12応手。
- https://chatgpt.com/space/page_8567fa3d59488191aacd562c4d76fb17 を再読。sequence 5、3番目に新ビューア、旧3件保持。Space内実機操作は未確認。
