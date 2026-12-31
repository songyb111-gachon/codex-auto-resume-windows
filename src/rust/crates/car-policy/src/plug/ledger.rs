//! Access to the database during a claim (P11).

use car_machine::json::Value;
use car_machine::lax::Fault;

/// All rows of one statement, including SQL NULLs in their original positions.
pub type LedgerRows = Vec<Vec<Value>>;

/// The claim's own connection, under its authorizer, savepoint and transaction.
/// The authorizer allows writes to the plug's own database and protects core's schemas.
pub trait Ledger {
    /// `connection.execute(statement, parameters)`, its rows read out whole.
    fn execute(&mut self, _statement: &str, _parameters: &[Value]) -> Result<LedgerRows, Fault> {
        Err(Fault::from_class("ProgrammingError"))
    }

    /// Lend the connection for this callback only, to a plug using the same database library.
    /// Call `with` once and return true, or leave it uncalled and return false if unavailable.
    fn lend(&mut self, _with: &mut dyn FnMut(&dyn std::any::Any)) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::Ledger;

    #[test]
    fn the_default_lends_nothing() {
        struct Empty;
        impl Ledger for Empty {}
        let ledger: &mut dyn Ledger = &mut Empty;
        assert_eq!(
            ledger.execute("", &[]).unwrap_err().class(),
            "ProgrammingError"
        );
        assert!(!ledger.lend(&mut |_| panic!("no connection to lend")));
    }
}
