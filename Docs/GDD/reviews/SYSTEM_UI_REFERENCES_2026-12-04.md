# Windows system UI references

2026-12-04 · Scope covers the shared in-game menu, save and load, settings and controls, notifications, and confirmation prompts.

## Examples documented by publishers and developers

| Game | Documented screen or behavior | Application to evaluate in FES |
| --- | --- | --- |
| Uncharted Waters IV HD | The shared Functions command offers save and load in towns and at sea. [Official manual](https://www.gamecity.ne.jp/manual/dk4HeN38/jp/2100.html) | Make the same menu available from the world map and locations such as the guild, market, and harbor. |
| Nobunaga’s Ambition: Tenshoki HD / Ranseiki | Tenshoki shows the strategy map behind the centered Functions menu and reserves the top slot for autosave. Ranseiki documents the save slots and overwrite confirmation. [Tenshoki menu](https://steamcdn-a.akamaihd.net/steam/apps/370730/manuals/steam-nobu6HD-jp-mnl.pdf#page=7) · [Ranseiki save screen](https://cdn.akamai.steamstatic.com/steam/apps/628120/manuals/Nobunaga9WPK.pdf#page=6) | Keep the current location visible behind the shared menu and make the roles of automatic and manual slots clear. |
| Eastward | An update added a high-resolution UI and allows graphics modes to be changed from in-game settings. [Official update and comparison images](https://store.steampowered.com/news/posts/?appgroupname=Eastward&appids=977880&enddate=1658318745&feed=steam_community_announcements) | Keep pixel art in the environment and frames while rendering text, prices, and shortcuts legibly at Windows scale settings. |
| Anno 117: Pax Romana | Ubisoft documents adjustable UI size, key rebinding, and notification display duration. [Ubisoft accessibility spotlight](https://news.ubisoft.com/en-us/article/2FfSSEUp1jtg9isC9NxowP/anno-117-pax-romana-accessibility-spotlight) | Group display, sound, and controls for easy access. Check how scale changes affect figures and columns in the ledgers. |
| Against the Storm | Players can enable automatic pauses for events such as a season change or trader arrival. [Developer update](https://eremitegames.com/camps-update-1/) | Show transaction results briefly and retain them in a log. Give time-critical notifications, such as expiring contracts, a direct action to open the affected contract. |
| Forza Horizon 4 | When changes are unsaved, a confirmation prompt offers leaving or returning. [Official Xbox screenshot](https://learn.microsoft.com/en-us/xbox/images/gaming-accessibility/forza-unsaved-changes.png) | Identify the save being overwritten or the unsaved progress that would be lost when leaving or loading. |

## Flows to evaluate in a mockup

1. Open the shared System Menu from a location scene. Offer Resume, Save, Load, Settings, and Return to Title. Resume restores the location and panel from which the player opened the menu.
2. For each slot, show the location, in-game week, and real-world save time. When the player selects an occupied slot, display its details alongside Overwrite and Cancel. Slot presentation and timestamps are mockup assumptions.
3. Evaluate the existing Escape behavior in the guild and market panels alongside the shared menu shortcut. The first candidate closes the topmost panel, then opens the System Menu on the next Escape press from the scene. A visible System Menu control remains available inside locations.

Findings come from public manuals and developer materials. Running the reference games to verify exact input sequences and Windows scale behavior remains outside this reference pass.
