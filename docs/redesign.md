# tsume-lab 作意導出の最小設計（2026-12-14）

[正本 #222](https://github.com/attaka/rust-tsume/issues/222) の本文全5節（12,531字）と7コメントを照合した。[差し替え](https://github.com/attaka/rust-tsume/issues/222#issuecomment-7501002850)後の本文に、[提案](https://github.com/attaka/rust-tsume/issues/222#issuecomment-7505239397)の[採用決定](https://github.com/attaka/rust-tsume/issues/222#issuecomment-7507361011)を反映した版を使う。過去コメント中の厳格規約を既定に戻さない。
[解題と検証 #221](https://github.com/attaka/rust-tsume/issues/221)、[変化 #220](https://github.com/attaka/rust-tsume/issues/220)、[無駄合研究 #233](https://github.com/attaka/rust-tsume/issues/233)は用途・回帰例の参照先。研究用の判定を正本の規約へ昇格させない。

## 1　数式と実装の対応

A は攻方、D は玉方。以下の「追加」は実装予定。採用した探索器が証明する命題と条件が一致した場合だけ、その結果を使う。

|正本|再利用と追加する判定|
|---|---|
|§1 初形・状態 x=(s,h)|Position と StateInfo に初期履歴 h₀ からの手順を再生。ValidInit は駒種ごとに総数 T と盤上 B、攻方持駒 H_A から省略時 H_D=T−B−H_A を補い、明示時は総数以下。D玉1、A玉0または1、A番、D非王手、二歩・行き所のない駒等を検査。欠けたA玉の Check は偽。|
|§1 L_basic → L_shogi → L₀|LEGAL_ALL で不成も取得。打歩詰は既に除外されるため L_basic の検査には除外前候補が必要。自玉放置等を除いた基本合法手に対する打歩詰判定を両側で照合する。逆王手の歩打ちへの応手も基本合法性で判定し、攻方王手限定や無駄合除外を先に掛けない。突歩は対象外。将棋合法手と、Aは王手のみ、Dは全応手の L₀ を別表示。|
|§4 F_rep|h₀ 込みで盤・両持駒・手番の完全一致添字 J を求める。既定 K=4、回数≧K かつ最初の一致から現在まで全D番でD王手。キーだけの一致、探索内ループ、優等局面を代用しない。履歴不明を空履歴扱いしない。|
|§2 強制詰み|基本は L=L₀、全手 c=1。M は王手されたDに応手なし。失敗 F と排他。Wₖ は k 手内で強制できること。DFPN の攻方一手の証拠と玉方全応手の被覆を確認。一本の合法な詰手順では不足。|
|§2 最短 d|W_d と ¬W_{d−1} を両方確認（M は0）。期限内の反証だけなら下界、強制詰みだけなら上界。探索打切りは反証にしない。|
|§2 駒余り込み V|M で (0,b)、A持駒空なら b=1、余れば0。V⁰ は他で∞。Vᵏ⁺¹ は M で同値、F・非詰の空集合で∞、他は 1⊕Vᵏ(子) の A最小・D最大。⊕ は手数に加算、∞は吸収。V=infₖ Vᵏ、(n,0)<(n,1)<(n+1,0)<∞。基本モデルの最初の有限値は安定する。証明済みの子境界を同じ演算で集約し、長さだけなら [(d,0),(d,1)] に留める。|
|§3 最善手と本手順|vₓ(m)=c⊕V(子)、O={m∈L : vₓ(m)=V(x)}、C={m∈L : d(子)<∞}。全手を所属・非所属・未確定に分ける。全 O 分岐の到達集合 P★、そのうち M までの全本手順 Π★ を保持。PV は一候補。O の一手を証明しても集合の列挙完了とは限らない。|
|§5 玉方唯一性|選択手の辺込み上下界が手数 n で一致し他手の上界手数がすべて n 未満なら唯一最長。組 (n,b) で一致し他の上界がすべて辞書順で小なら唯一最善。同手数で駒余りだけ違う例を分ける。|
|§4 作意と無駄合|単一の飛・角・香・龍・馬による遠隔王手の開区間へ入る L₀ を I とし、打合・移動合と玉から最大座標差≧2の中合を記録。両王手・近接は空。U⊆I は未確定。即捕獲可、捕獲後の詰み、駒余りはいずれも単独で根拠にならない。|
|§5 完全性|ValidInit ∧ LegalMateLine(α) ∧ OptimalAlong(α) ∧ V(root)=(N,1) ∧ 全 P★ の攻方番で Unique_R ∧ Extra_R。提示なしなら検証した α,N を出す。完全は全項の証明、不完全は採用規約で再生可能な反例、それ以外は Unknown。候補一本の否定を作品全体の否定にしない。|

**変化と余詰**　α の既消費手数 p と作品全体の (N,1) を基準にする。玉方応手の E=p⊕v が∞なら逃れ、有限で基準超なら変長、等値は変同、(N,0) は同手数駒余り、短ければ短い変化。末尾の p=N−2 と局面固有の d(y)=2 を区別。攻方の子が∞なら紛れ。全最善分岐の攻方で |C/∼|≥2 を調べ、長い別解も含める。劣後応手後に最善進行して現れる複数解は変化内別詰として区別する。変別は戦略 σ で (N,1)≤(p+1)⊕Vσ<∞ を検査。C∖O の一回逸脱による (N,1)≤(p+Δ)⊕v<∞ は十分条件のみ。反復失敗前の迂回もあり得る。変別だけで欠陥としない。

**非限定**　同一手または同一駒・同一移動で両方合法、直ちに詰み、攻方持駒も一致する成・不成のみ同値。R₀ は (N≥3 ∧ d(x)=1) ∨ |C/∼|=1、Extra は真。1手作品は例外なし。strict は常に後者。d=1 で長い別解を含む場合も本文の式を適用し、別解の存在自体は記録する。

**規約の分離**　基本モデルでは全合を残す。作意に無駄合規約が必要で決まらなければ作意欄は Unknown。枝除外なら L_U=L₀∖U と M_U を再計算し全応手除外時の捕獲前の持駒評価を明記。ゼロコストなら L₀ を保ち対応捕獲と対で0、実深さ k と計上 n を分け、最初の有限値で確定せず有限実手数での最適終端を別証明する。両案とも規約決定まで有効にしない。

## 2　やねうら王の採用箇所

2026-12-14 調査時の上流 HEAD [7db73805414fa3878da948d25e063c60781a3a42](https://github.com/yaneurao/YaneuraOu/tree/7db73805414fa3878da948d25e063c60781a3a42/source) に固定。以下は source/ 相対。Mac arm64 で make -j4 normal YANEURAOU_EDITION=YANEURAOU_MATE_ENGINE TARGET_CPU=APPLEM1 COMPILER=clang++ EXTRA_CPPFLAGS=-DGPS_DFPN_RESEARCH_OPTIONS のビルド成功。最後のフラグが研究用 USI オプション公開に必要。

|ファイル・機能|利用範囲と制約|
|---|---|
|position.h/.cpp の Position::set, do_move, undo_move, StateInfo, gives_check, legal_pawn_drop、movegen.h の MoveList&lt;LEGAL_ALL&gt;|盤・持駒・王手・打歩詰・全合法手・差戻し。is_repetition の戻り値単独で F_rep を決めない。|
|mate/mate.h の Mate::Dfpn::MateConfig, MateGoal|AnyMate は存在候補、PreferShort は短さ優先、OptimalLine は最短・最長候補。max_nodes・max_depth・max_time_ms・need_pv・history・repetition の実効値を記録。列挙型の存在は各実装での対応を保証しない。|
|mate/gps_dfpn/history_dfpn_solver.h の HistoryDfpnSolver::set_history, set_config, alloc, set_tree_node_limit, mate_dfpn, get_pv|第一候補。prepare_history_proof で再生。set_max_game_ply と根手数から実効深さを確認。OptimalLine が確定しない場合の none と RefutedWithinDepth はどちらも none なので内部 result.status が必要。config_ の直接参照は goal のみ。set_hash_table は空実装。|
|同 history_dfpn_prototype.h の HistoryDfpnPrototype::extract_optimal、history_certificate_table.h、bounded_history_certificate_table.h|既存の探索・証明再利用を維持。通常 MaxPlies=13、Frontier 試験経路はビルド条件で21/31。witness と optimal_line を区別。手数最適化は b、全 O、全 C の証明を提供しない。履歴・残り深さ・規約の異なる証明を流用しない。|
|同 history_gps_solver.h、repetition_history.h|IncludePrior/Fourfold と AnyMate の比較用。キー出現回数から連続王手は導けない。長手数の存在候補にも最短の保証を付けない。|
|engine/yaneuraou-mate-engine/yaneuraou-mate-search.cpp、testcmd/gps_engine_interface_corpus.cpp|USI 試験と直接呼出しの突合。Worker は独自に停止を監視。USI の checkmate 出力だけでは子別の証明を取り出せない。|

## 3　他の再利用資産

- [rust-tsume 17ade61](https://github.com/attaka/rust-tsume/tree/17ade61bc1b1dff13c93f2fedb0d809b4a9820ef)（MIT OR Apache-2.0）。src/proof.rs の MateValue と verify_proof_covering、proof_history.rs の check_proof_dag_history_for、shortest.rs の minimize_strict_mate_with_bounds、convention.rs の LengthBounds / CertificationStatus、oracle::solve_graph_with_frontier を小局面・証明検算に使う。nominal_oracle.rs の NominalPolicy は規約を明記した比較に限定。異なる証明形式を相互に無条件で信用しない。bench/corpus/corpus.csv、bench/problems_core.tsv、tests/req008_z086_causal_tests.rs の局面をローカル参照。
- [KHO f6ea132](https://github.com/attaka/KomoringHeights-optimized/tree/f6ea1320b1e663fb252499257a824ef699747205)（GPLv3）。source/engine/user-engine/komoring_heights.hpp の KomoringHeights::ProbeVerificationWithLen, Search, BestMoves を別プロセス比較に使用。waste_verification.hpp の InterpositionMove の幾何条件を照合し、WasteWitness は最大10の制約を記録。completeness_verifier.hpp は31手以内・最適枝中心のため長い別解の排除には不足。異なる版の Position を混在させない。
- [shtsume cea79b1](https://github.com/hkijin/shtsume/tree/cea79b199e2bb27457c051aad77ba6c921abf2d2)（MIT）。source/nevasion.c の generate_evasion は応手を絞るので全応手証明に使わない。ndtools.c の PN/DN・駒余り情報は差分調査用。
- 盤面候補は [shogi-player 2.0.0](https://shogi-player.netlify.app/reference/props/)（AGPL-3.0）の既製 Web Component。sp_body、sp_turn、sp_controller、sp_slider は将来の検証候補。独自 JS を書かない。JS 実行自体も不要な経路を優先し、既存の静的盤面出力が利用できればそちらを使う。
- やねうら王は GPLv3。直接リンク版は GPLv3 互換で管理し、配布時に対応ソース・変更・ビルド方法・著作権表示とライセンス（GPS 部の OSL-LICENSE.txt を含む）を提供。比較ツール・UI の条件は個別確認し、作品の転載可否とコードの許諾は分ける。非公開入力は配布しない。

## 4　不足部分

1. 入力の省略解釈、初形検査、履歴条件の照合。SFEN の読込成功だけでは ValidInit を保証できない。
2. 既存証明から辺別の上下界・根拠・未被覆手を取り出す C++ の薄い変換。全合法手と照合し、証明が無い手にも未確定の行を残す。手数しかない枝の b を決め打ちしない。
3. §3〜5 の集合・規約・証拠の表示。既存の無駄合フィルタと最適PVでは規約別の完全性を説明できない。候補ごとに独立に根拠を保存し、最初の候補で打ち切らない。
4. ローカル表示と再生。初形から選択した分岐の履歴を保持する。探索・指し手生成・置換表・描画を新規実装しない。

## 5　最小構成

現行は初形＋h₀ → Python 3 標準ライブラリの CLI → やねうら王 C++（USI、d、labfacts）と別プロセスの rust-tsume 再生照合 → テキスト・JSON。探索は C++ 内のみ。次段階で必要な証明だけ C++ から取り出す。将来のローカル画面は盤・両持駒・SFEN、PVと作意候補の別々の再生、前後・変化リンク、全合法手と L₀、各手の [下界,上界]、I・U の理由、未確定箇所と停止理由を併記する。結果にコミット、予算、履歴、K、規約、∼、無駄合モデルを保存。解題と完全性検証を別入口にする。旧 Rust サーバーと JS 画面への依存は設けない。

## 6　実装単位と受入条件

|順|実作品と合格条件|
|---|---|
|0 直接実行|z147 の初形、探索設定、PVまたは停止理由を保存。終局と手順を再生し、公称7手と既存比較29手を期待値として強制しない。|
|1 盤面と合法手|最新指示に従い z147 の分岐を CLI・JSON で前後照合。Web は形式安定後。各手の両持駒・SFEN・全候補・未証明境界を確認。z086 双玉、片玉、不成、打歩詰、h₀ 境界を照合。|
|2 強制と最短|短い実作品で全応手被覆と一手短い深さでの反証を別表示。予算削減で Unknown に戻る。z010（19手）等で上限外を不詰としない。|
|3 評価と本手順|同手数で b の異なる実例で全手の境界、O、Π★ を検算。z010 の S*5g、S*4g と変化内別詰を追跡。長い別解と最善手を区別。|
|4 作意候補|z086（15手）の14手目以降の実4手と公称2手、z147 の連続合、z206（43手）の49手候補末尾3対を個別に比較。厳密深さ内の反証を公称手数へ転用しない。判定根拠がない合は残し、規約依存の結論を保留。|
|5 検証|全 P★ の攻方で R₀ と strict を比較。1手と3手以上の最終手例外、同一移動の成・不成、玉方同率枝、長い余詰、未探索枝を検査。完全・反例・Unknown の各結果を盤面から追試可能にする。|

各単位で初形・分岐局面・手順・証拠と未解決点を提出する。最小の成功例は実作品で根の V と各選択の最適性、終端、適用規約を追試できること。未確定規約の決定、新しい探索法、大規模な抽象化は承認前に導入しない。


## 7　現行系からの移行と分類

現行 Rust サーバーは入力手順の合法性確認用。手入力の PV とメモには全応手の証拠がない。既存 JS は変更せず、新経路はまず CLI と JSON、盤表示はやねうら王の d。独自の盤描画は不要。

|分類|対象と条件|
|---|---|
|1 直接|やねうら王の Position、合法手生成、局面表示、既存 DFPN を候補探索に利用。|
|2 接続|USI の候補・予算・実測ログ、RT の検算・コーパス、SH・KHO の比較。各エンジンを別プロセスで扱う。|
|3 修正|王手・合駒候補・日本語表記の出力、履歴探索内部の停止理由公開。標準 USI だけでは不足。|
|4 不適合|応手削減済みの木による全応手認証、TT キーによる同一履歴認定、既存の公称値による U 確定。|
|5 追加|§4 の照合と規約判定。既存の PV に全枝の証明・規約情報がない。|

§6 の0–1が Phase 1、2が Phase 2、3–5が Phase 3。Phase 4 は同じ初形・履歴で各探索器の結果と公表手順を根から比較し、初めて異なる手・評価・規約を記録。Phase 5 は認証後の実測に限定し証拠の一致を要求。Phase 6 は100手超からミクロコスモス級へ進み、途中打切りを含め再生・検証可能にする。

## 8　Phase 2 の実装範囲

初形 h₀、L₀、全着手コスト1、上限13手に限定。Wₖ は k 手以内に強制詰みがあるという命題。

- やねうら王の source/mate/gps_dfpn/history_dfpn_prototype.h にある capture_certificate と capture_refutation を利用。certificates.patch で history_dfpn_solver.h から完全な木を取り出す。OptimalLine の改良前の証拠を含むため、PV 長を証明手数に流用しない。
- src/bin/verify.rs は別プロセス。標準入力の木を `target/debug/verify SFEN mate|refute K` で再検査する。Wₖ は rust-tsume の check_proof_dag_history_for と ContractB を使い、攻方1手・玉方全応手・詰み終端を検査する。
- ¬Wₖ の既存 BoundedDisproofCertificate は外部からの検査に必要な処理が非公開。提示された枝だけを rust-tsume の checking_moves（攻方全王手）と legal_moves（玉方1応手）で照合する。残り0でも先に詰み終端を検査し、詰みなら反証は成立しない。履歴再訪に依存する結論は保留。証拠欠落や検査失敗から反対の命題を導かない。
- engine/analyze.py の certify は検査済みの詰み木の高さ d が2以上なら d−1 手を追加照会する。手数境界は同じ履歴の辺にだけ付け、当該手を含む。W_d と ¬W_{d−1} がそろうと、攻方は詰み木の選択、玉方は反証木の選択をたどる。相手側の木はその手を網羅するので、d≧2 なら子で W_{d−1} と ¬W_{d−2} が成立する。最後は詰み木の1手で終端を再検査する。length_line はこの交点の一例。駒余りを含む値、最善手集合、本手順、無駄合、作意、完全性、無制限の不詰はこの推論の対象外。
- src/bin/verify.rs の単体テストで深さ境界と枝の過不足、engine/test_certificate.py で実作品、応手を削った木、1ノード打ち切りを検査する。

### §2–3 の評価値と本手順

`src/bin/verify.rs` の finishes は受理済み証拠の末端付近で rust-tsume の王手と全応手を再生成する。即詰みなら着手後の攻方持駒から b を記録する。応手があれば、その王手を含め詰みまで最低3手かかる。即詰みでないことから不詰は導かない。

`engine/values.py` は同じ初形・同じ着手列の証拠だけを重ねる。¬Wₖ は下界 (k+1,0) を与える。攻方の下界と玉方の上界には全手の被覆が必要で、逆側の境界には一手の証拠を使える。上下界が一致した節点で、同値が証明された辺だけを M までたどる。所属不明の兄弟があれば列挙完了を宣言しない。検査は engine/test_certificate.py の test_surplus、test_missing_reply、test_nine、test_bounded で行う。
