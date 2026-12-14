use super::*;

const TOYBOX: &str = "3sks3/9/4+P4/9/9/+B8/9/9/9 b S2rb4gs4n4l17p 1";

fn toybox_proof() -> (Board, ProofDag) {
    let board = Board::from_sfen(TOYBOX).unwrap();
    let mut dag = ProofDag::new();
    let left = dag.add_attack(Move::from_usi("S*6b").unwrap(), ProofDag::MATED_ID);
    let right = dag.add_attack(Move::from_usi("S*4b").unwrap(), ProofDag::MATED_ID);
    let defense = dag.add_defend(vec![
        (Move::from_usi("6a5b").unwrap(), left),
        (Move::from_usi("4a5b").unwrap(), right),
    ]);
    let attack = dag.add_attack(Move::from_usi("9f5b").unwrap(), defense);
    dag.set_root(attack);
    (board, dag)
}

#[test]
fn toybox_proof_checks_both_replies() {
    let (board, dag) = toybox_proof();
    let proof = confirm(&board, &dag, &mut Control::new(None, None, None)).unwrap();
    assert_eq!(proof.upper_bound, 3);
    assert_eq!(proof.pv[0], "9f5b");
    assert!(matches!(
        proof.pv[1..].join(" ").as_str(),
        "6a5b S*6b" | "4a5b S*4b"
    ));
    assert_eq!(proof.history_nodes, 6);
    let mut defenses: Vec<_> = proof
        .defenses
        .iter()
        .map(|entry| (entry.ply, entry.reply.as_str(), entry.remaining_upper_bound))
        .collect();
    defenses.sort_unstable();
    assert_eq!(defenses, [(2, "4a5b", 1), (2, "6a5b", 1)]);
}

#[test]
fn proof_with_a_reachable_defense_omitted_is_rejected() {
    let (board, mut dag) = toybox_proof();
    let ProofDagNode::Attack { child, .. } = dag.nodes[dag.root.0 as usize] else {
        panic!("expected attack root");
    };
    let ProofDagNode::Defend { ref mut replies } = dag.nodes[child.0 as usize] else {
        panic!("expected defense after the first attack");
    };
    let omitted = replies.pop().expect("expected a second legal reply");
    assert_eq!(replies.len(), 1);
    let retained = replies[0];
    assert!(confirm(&board, &dag, &mut Control::new(None, None, None)).is_err());

    let ProofDagNode::Defend { ref mut replies } = dag.nodes[child.0 as usize] else {
        panic!("expected defense after the first attack");
    };
    replies.push((retained.0, omitted.1));
    assert!(confirm(&board, &dag, &mut Control::new(None, None, None)).is_err());
}

#[test]
fn exhausted_verification_is_unknown_even_when_search_reports_mate() {
    let report = analyze(
        TOYBOX,
        false,
        Limits {
            verification_nodes: 0,
            ..Limits::default()
        },
    )
    .unwrap();
    assert_eq!(report.search_status, "mate");
    assert_eq!(report.forced_mate, "unknown");
    assert_eq!(report.shortest, "unknown");
    assert_eq!(report.work_judgment, "unknown");
    assert!(report.proof.is_none());
    assert!(report
        .stop_reason
        .unwrap()
        .starts_with("proof_check_stopped:"));
}

#[test]
fn expired_search_budget_is_unknown() {
    let report = analyze(
        TOYBOX,
        false,
        Limits {
            stage_ms: 0,
            ..Limits::default()
        },
    )
    .unwrap();
    assert_eq!(report.search_status, "unknown");
    assert_eq!(report.forced_mate, "unknown");
    assert!(report.proof.is_none());
    assert!(report.stop_reason.is_some());
}

#[test]
fn fourth_occurrence_stops_the_path_audit() {
    let (board, dag) = toybox_proof();
    let sfen = board.to_sfen();
    let key = sfen.rsplit_once(' ').unwrap().0.to_owned();
    let mut audit = PathAudit {
        attacker: board.turn,
        dag: &dag,
        history: HashMap::from([(key, 3)]),
        pv: &[],
        defenses: Vec::new(),
    };
    let reason = audit
        .check_paths(&board, dag.root, None, &mut Control::new(None, None, None))
        .unwrap_err();
    assert_eq!(reason, "proof_path_reaches_perpetual_check");
}

#[test]
fn missing_disproof_stays_unknown_and_defender_complement_is_opt_in() {
    let root = "4k4/9/9/9/9/9/9/9/9 b - 1";
    let explicit = analyze(root, false, Limits::default()).unwrap();
    let complemented = analyze(root, true, Limits::default()).unwrap();
    assert_eq!(explicit.root_sfen, root);
    assert_eq!(explicit.defender_hand, "explicit");
    assert_eq!(complemented.defender_hand, "complement_if_omitted");
    assert_eq!(
        complemented.root_sfen,
        "4k4/9/9/9/9/9/9/9/9 b 18p4l4n4s4g2b2r 1"
    );
    for report in [explicit, complemented] {
        assert_eq!(report.search_status, "no_mate");
        assert_eq!(report.forced_mate, "unknown");
        assert_eq!(report.shortest, "unknown");
        assert_eq!(report.work_judgment, "unknown");
        assert_eq!(
            report.stop_reason.as_deref(),
            Some("disproof_certificate_unavailable")
        );
        assert!(report.proof.is_none());
    }
}
