pub trait RegisterAccountUseCase {
    fn execute(&self) -> iam_domain::Account;
}
