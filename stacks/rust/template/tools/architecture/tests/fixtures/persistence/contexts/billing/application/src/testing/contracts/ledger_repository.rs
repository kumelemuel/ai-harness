pub async fn insert_of_an_existing_entry_already_exists() {}

#[macro_export]
macro_rules! ledger_repository_contract {
    () => {
        #[test]
        fn concurrent_entries_keep_one() {}
    };
}
