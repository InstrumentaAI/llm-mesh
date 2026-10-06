use llm_mesh_gateway::stores::{
    ConfigurationStore, ConfigurationStoreError, PostgresConfigurationStore,
};
use sqlx::postgres::PgPoolOptions;

#[tokio::test]
async fn preserves_the_sqlx_cause_when_the_pool_is_unavailable() {
    let pool = PgPoolOptions::new()
        .connect_lazy("postgres://localhost/llm_mesh")
        .expect("test database URL should be valid");
    pool.close().await;
    let store = PostgresConfigurationStore::new(pool);

    let error = store
        .list_clients()
        .await
        .expect_err("a closed pool should be unavailable");

    match error {
        ConfigurationStoreError::Unavailable { source } => {
            assert!(source.downcast_ref::<sqlx::Error>().is_some());
        }
        other => panic!("expected unavailable error, received {other:?}"),
    }
}
