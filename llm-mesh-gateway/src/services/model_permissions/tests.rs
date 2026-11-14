use super::*;
use uuid::Uuid;

fn permission(effect: &str) -> RawModelPermissionRecord {
    RawModelPermissionRecord {
        client_id: Uuid::from_u128(1),
        model_id: Uuid::from_u128(2),
        effect: effect.to_owned(),
    }
}

#[test]
fn builds_allow_and_deny_permissions() {
    let second_model = Uuid::from_u128(3);
    let snapshot = build_model_permission_snapshot(RawModelPermissionSnapshot {
        permissions: vec![
            permission("allow"),
            RawModelPermissionRecord {
                client_id: Uuid::from_u128(1),
                model_id: second_model,
                effect: "deny".to_owned(),
            },
        ],
    })
    .unwrap();

    assert_eq!(
        snapshot.effect_for(Uuid::from_u128(1), Uuid::from_u128(2)),
        Some(ModelPermissionEffect::Allow)
    );
    assert_eq!(
        snapshot.effect_for(Uuid::from_u128(1), second_model),
        Some(ModelPermissionEffect::Deny)
    );
}

#[test]
fn rejects_an_unsupported_effect() {
    let error = build_model_permission_snapshot(RawModelPermissionSnapshot {
        permissions: vec![permission("ALLOW")],
    })
    .err()
    .unwrap();

    assert!(matches!(
        error,
        ModelPermissionSnapshotError::UnsupportedEffect { .. }
    ));
}

#[test]
fn rejects_duplicate_permissions() {
    let permission = permission("allow");
    let error = build_model_permission_snapshot(RawModelPermissionSnapshot {
        permissions: vec![permission.clone(), permission],
    })
    .err()
    .unwrap();

    assert!(matches!(
        error,
        ModelPermissionSnapshotError::DuplicatePermission { .. }
    ));
}
