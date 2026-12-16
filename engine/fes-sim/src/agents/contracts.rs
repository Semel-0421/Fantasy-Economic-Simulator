//! Supply contracts, including past-due physical deliveries.
use super::columns::native_table;

native_table! {
    /// Standing supply contracts between two parties.
    ContractTable, "agents.contracts", 3,
    {
        seller: i32,
        buyer: i32,
        from_cell: i32,
        to_cell: i32,
        from_node: i32,
        to_node: i32,
        quantity: i32,
        unit_price: i64,
        end_turn: i32,
        prepaid: i64,
    } since 3 { undelivered: i64 }
}
