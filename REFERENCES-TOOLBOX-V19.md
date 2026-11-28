# v19 · Two-tool overlay and editable event references

The floating menu contains only Speed and Auto click. Speed uses a small 300×200 canvas-unit panel without a full-screen input blocker. The two-tool menu is 248×188, anchored near the draggable speed badge. Holding the badge for two seconds still opens Speed. Auto keeps v18's in-game node listener, explicit point picking, language catalogs and font repair.

## Administration

Events / Gacha → **Mẫu từ ảnh / Ảnh tham chiếu**:

- Normal/luck, VIP and King/svip each have their own eight-slot pool, currency and version. Changing VIP no longer changes other wheels. The old shared pool remains the fallback for unconfigured wheels and score draws.
- Screenshot samples fill the visible item/count fields and leave weights blank. Each weight is required before saving; hidden X7 rates are not invented. The VIP hero fragments and slot ordering require visual review.
- The dice board has 58 individually editable cells; each cell can be a reward list or an event. Default four repeating groups remain compatible. Preview and actual roll use the same map. The screenshot sample fills 17 identifiable positions and a 100-ancient-coin lap reward. Unmapped cells retain current configuration.
- Ancient Ruins Exchange (ID 2) is added separately from guild exchange (ID 1). It starts disabled and uses Ancient Coins #93. Editable screenshot rows: title #604 for 888 (limit 1); SP chest #724 for 200 (10); title #601 for 888 (1); capsule #60005 for 150 (5); Bulma capsule #60006 for 666 (3); upgrade energy #60007 ×2000 for 100 (20).
- Exchange limits can reset daily or once per scheduled event window. Event limits require explicit dates and survive midnight. Existing purchase histories are preserved.
- A free 50-Gem gift opens an editable event draft. Paid package quantities/prices are displayed as screenshot references; source ¥ labels do not attest real payments. Existing Gem/voucher offers remain editable in Economy.
- Gogeta SP reference opens a draft with role #105804, 2000 Gem/draw, 60 Gem draws/day and pity 100. Its pool/rates remain private-server settings to review before saving.

This is a screenshot-reference catalog and compatible backend implementation, not the original X7 server calendar or hidden probabilities. Samples do not overwrite active events automatically.

Server build: `eng-sp-sss-reference-events-v19`, schema 30. Update server for the new editors/pools, and install/sign APK/IPA v19 for the compact toolbox. iPhone-native playback is not verified in this workspace.
