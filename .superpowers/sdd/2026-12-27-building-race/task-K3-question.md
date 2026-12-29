# Question on Task K3: which grade does a site order?

**May a site order the middle grade, in place of the lowest one the plan names?**

- The plan: "One order for each good, lowest grade, through `open_entry`".
- The code: a merchant (`job_requests.rs`, `flow_requests.rs`) and the player (`requests/player.rs`) hand over exactly the grade of the entry. Only a member of the guild that received it may bring a better one (`Request::wanted_goods`).
- The data: every recipe for cut stone, brick, lumber, hand tools and furniture puts out Mid, in both sets. In the free set each place that trades cut stone has a cell and a price for Low too (780, against 1,300 for Mid), but no recipe fills it.
- So an order for Low cut stone would stand at about 858 coins, under the price of the stone that is made. No merchant and no player could fill it with that stone, and a member maker at the place would give Mid stone for 858 instead of 1,300. BM2 wants a merchant, a carrier or the player to live on a site far away.

**Proposal:** the site orders Mid, the grade its bill counts in and its cap is taken from, as a workshop orders the grade of its recipe. A member maker may still bring a better one, and on the market any grade serves, as today.

Until there is an answer the grade stands in one place and is the lowest, as the plan says.
