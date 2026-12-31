use std::fs;
use std::path::Path;

const CASH_FIELDS: &[&str] = &[
    "cash",
    "coins",
    "float",
    "reserve",
    "international_reserve",
    "escrow",
    "household_cash",
    "facility_cash",
    "group_cash",
    "bank_reserve",
    "fund",
    "crown",
];

fn after_index(text: &str) -> Option<&str> {
    if !text.starts_with('[') {
        return None;
    }
    let mut depth = 0;
    for (index, ch) in text.char_indices() {
        match ch {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(text[index + 1..].trim_start());
                }
            }
            _ => {}
        }
    }
    None
}

fn assignment(text: &str) -> bool {
    text.starts_with("+=")
        || text.starts_with("-=")
        || text.starts_with("*=")
        || text.starts_with("/=")
        || (text.starts_with('=') && !text.starts_with("=="))
}

fn direct_write(line: &str) -> bool {
    let key_char = |c: char| c.is_ascii_alphanumeric() || c == '_';
    CASH_FIELDS.iter().any(|field| {
        line.match_indices(field).any(|(offset, _)| {
            let before = &line[..offset];
            let after = &line[offset + field.len()..];
            if before.chars().next_back().is_some_and(key_char)
                || after.chars().next().is_some_and(key_char)
            {
                return false;
            }
            let after = after.trim_start();
            after_index(after).is_some_and(assignment)
                || (before.ends_with('.') && assignment(after))
                || [".push(", ".fill(", ".clear(", ".resize("]
                    .iter()
                    .any(|method| after.starts_with(method))
        })
    })
}

fn allowed(path: &str, line: &str) -> bool {
    match path {
        // Detached job columns are reattached after buffered transfers.
        "agents/merchants/aggregate.rs"
        | "agents/merchants/flow_requests.rs"
        | "agents/merchants/state.rs"
        | "agents/production/mod.rs" => {
            !line.contains("+=")
                && !line.contains("-=")
                && !line.contains(".push(")
                && !line.contains(".fill(")
                && !line.contains(".clear(")
        }
        // The nobles' and the crowns' purses, moved out for a buying job and put back.
        "economy/sovereign_sales.rs" => matches!(
            line,
            "nobles.cash = self.noble_cash;" | "fiscal.crown = self.crown_cash;"
        ),
        // Version three restores a world in which the legacy wallet has no balance.
        "agents/purses.rs" => line == "self.float.fill(0);",
        // Opening allocation held in a temporary table before it enters the world.
        "agents/banks.rs" => matches!(
            line,
            "self.international_reserve[c] += amount;"
                | "self.reserve[*n] += share;"
                | "self.international_reserve[c] += amount - share * members.len() as i64;"
        ),
        "agents/facilities.rs" => line == "self.cash.push(new.cash);",
        "agents/module.rs" => line == "facility_cash.clear();",
        "agents/player.rs" => line == "player.coins[continent] = config.player_start_cash;",
        "agents/groups.rs" | "agents/merchants/mod.rs" => line == "self.cash.push(cash);",
        "agents/securities.rs" => line == "self.cash.push(0);",
        // Save restoration and cash held in another slot of the same account.
        "agents/nobles.rs" => line == "self.cash[n] = r.read_i64()?;",
        "economy/household_cash.rs" => line == "self.cash[market] -= spent;",
        // The settlement caller takes possession of these slots before paying them out.
        "agents/requests/purse.rs" => line == "self.escrow -= coins;",
        // The player's own coins, parked in a purchase's escrow and returned from it.
        "agents/receipts/window.rs" => matches!(
            line,
            "purse.coins[currency as usize] -= coins;"
                | "purse.coins[currency as usize] = held.expect(\"cash balance overflow\");"
        ),
        // A sum in a local list; and the coins a merchant leaves behind before a trip, which its job
        // sets aside and which are back in its hands before the bank or the post takes them.
        "agents/merchants/coins_at_bank.rs" => matches!(
            line,
            "coins[row as usize] += amount;"
                | "self.s.cash[a] -= coins;"
                | "ctx.world.get_mut::<AgentTable>().cash[left.merchant] += left.coins;"
        ),
        // What a load owes the makers, added up in a local map; the coins move by the transfer of
        // whoever pays it.
        "agents/regional_guilds/names/carrying.rs" => line == "due.coins += part.coins;",
        // Disclosure cash is a derived balance, built from immutable world components.
        "stats/disclosure.rs" => matches!(
            line,
            "b.cash += rates.convert(facility_funds, node_continent, g);"
                | "b.cash += convert(own_coins(w, a), rates.continent(merchants.home[a]), g);"
                | "balance.cash += convert(amount, rates.continent(merchants.home[a]), group);"
                | "out[bank as usize].cash += coins;"
        ),
        // Not coins: the fund a holding of units belongs to, what the crown offers for bonds and
        // its stock of pieces.
        "agents/private_banks/fund.rs" => line == "self.fund.push(key.0);",
        "agents/bond_buyer.rs" => {
            line == "Buyer::Crown(nation) => offers.crown[nation as usize] -= part,"
        }
        "agents/credit.rs" => line == "self.crown = vec![0; nations];",
        "agents/investing.rs" => {
            line == "Account::CrownPurse(nation) => self.offers.crown[nation as usize] = coins,"
        }
        "agents/share_capital/companies.rs" => line == "held.fund.push(fund as i32);",
        "economy/treasure.rs" => line == "t.crown = vec![0; k * nations];",
        _ => false,
    }
}

fn scan(root: &Path, directory: &Path, violations: &mut Vec<String>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            scan(root, &path, violations);
            continue;
        }
        let relative = path
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if !relative.ends_with(".rs")
            || relative.ends_with("_tests.rs")
            || relative.contains("_tests/")
            // Modules the package of the merchant exits declares under `cfg(test)`.
            || relative.ends_with("/tests.rs")
            || relative.ends_with("/rig.rs")
            || relative.starts_with("testing/")
            || relative == "testing.rs"
            || relative == "stats/journal.rs"
            || relative == "stats/write_guard_tests.rs"
        {
            continue;
        }
        let source = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
        let production = source.split("\n#[cfg(test)]\nmod tests {").next().unwrap();
        for (index, line) in production.lines().enumerate() {
            let code = line.split("//").next().unwrap().trim();
            if direct_write(code) && !allowed(&relative, code) {
                violations.push(format!("{relative}:{}: {code}", index + 1));
            }
        }
    }
}

#[test]
fn cash_fields_have_no_direct_runtime_writes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut violations = Vec::new();
    scan(&root, &root, &mut violations);
    violations.sort_unstable();
    assert!(
        violations.is_empty(),
        "cash writes outside transfer:\n{}",
        violations.join("\n")
    );
}
