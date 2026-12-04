# Code ported from Lucide

Lucide (https://github.com/lucide-icons/lucide) is ISC licensed; the icons derived from Feather are MIT (both texts in `LICENSE` here).
Pinned commit: `2f44fd7ca3943a86f73de4416ab316c8261eb232` (default branch, shallow clone, 2026-12-04). Track tagged releases.

Sync rule: when Lucide ships a release, diff each `icons/<file>.svg` below and update the path strings in `crates/icons/src/data.rs`.

Changed on the way in: `<circle>`, `<ellipse>`, `<rect>`, `<line>`, `<polyline>` and `<polygon>` elements are written as the equal path
string; `<path d>` is verbatim. Dropped: the SVG wrapper, metadata `.json` files, tags. Our names differ from Lucide's where Lucide renamed an
icon (e.g. `triangle-exclamation-point` is our `alert-triangle`). The morph pairs in `crates/icons/src/morph.rs` are original, not ported.

| Parallax name | Lucide file (icons/) | Group |
|---|---|---|
| alert-circle | circle-exclamation-point.svg | Status |
| alert-triangle | triangle-exclamation-point.svg | Status |
| arrow-down | arrow-down.svg | Navigation |
| arrow-left | arrow-left.svg | Navigation |
| arrow-right | arrow-right.svg | Navigation |
| arrow-up | arrow-up.svg | Navigation |
| at-sign | at-sign.svg | Comms and people |
| back | chevrons-left.svg | Navigation |
| battery | battery.svg | Files and objects |
| bell | bell.svg | Status |
| bell-off | bell-off.svg | Status |
| bluetooth | bluetooth.svg | Files and objects |
| bookmark | bookmark.svg | Status |
| calendar | calendar.svg | Files and objects |
| camera | camera.svg | Media |
| cart | shopping-cart.svg | Files and objects |
| check | check.svg | Actions |
| check-circle | circle-check.svg | Status |
| chevron-down | chevron-down.svg | Navigation |
| chevron-left | chevron-left.svg | Navigation |
| chevron-right | chevron-right.svg | Navigation |
| chevron-up | chevron-up.svg | Navigation |
| clock | clock.svg | Files and objects |
| cloud | cloud.svg | Files and objects |
| copy | copy.svg | Actions |
| credit-card | credit-card.svg | Files and objects |
| download | download.svg | Actions |
| external-link | external-link.svg | Navigation |
| eye | eye.svg | Status |
| eye-off | eye-off.svg | Status |
| file | file.svg | Files and objects |
| file-text | file-text.svg | Files and objects |
| filter | funnel.svg | Actions |
| flag | flag.svg | Status |
| folder | folder.svg | Files and objects |
| folder-open | folder-open.svg | Files and objects |
| forward | chevrons-right.svg | Navigation |
| gift | gift.svg | Files and objects |
| globe | globe.svg | Files and objects |
| grid | grid-3x3.svg | Files and objects |
| heart | heart.svg | Status |
| help-circle | circle-question-mark.svg | Status |
| home | house.svg | Navigation |
| image | image.svg | Media |
| info | info.svg | Status |
| layout | layout-dashboard.svg | Files and objects |
| link | link.svg | Actions |
| list | list.svg | Files and objects |
| loader | loader.svg | Status |
| lock | lock.svg | Status |
| mail | mail.svg | Comms and people |
| map-pin | map-pin.svg | Files and objects |
| maximize | maximize.svg | Actions |
| menu | menu.svg | Navigation |
| message | message-square.svg | Comms and people |
| mic | mic.svg | Media |
| mic-off | mic-off.svg | Media |
| minimize | minimize.svg | Actions |
| minus | minus.svg | Actions |
| moon | moon.svg | Files and objects |
| more-horizontal | ellipsis.svg | Navigation |
| more-vertical | ellipsis-vertical.svg | Navigation |
| music | eighth-note.svg | Media |
| pause | pause.svg | Media |
| pencil | pencil.svg | Actions |
| phone | phone.svg | Comms and people |
| play | play.svg | Media |
| plus | plus.svg | Actions |
| redo | redo-2.svg | Actions |
| refresh | refresh-cw.svg | Actions |
| save | save.svg | Actions |
| search | search.svg | Actions |
| send | send.svg | Actions |
| settings | settings.svg | Actions |
| share | share-2.svg | Actions |
| sidebar | panel-left.svg | Files and objects |
| skip-back | skip-back.svg | Media |
| skip-forward | skip-forward.svg | Media |
| sliders | sliders-horizontal.svg | Actions |
| sort | arrow-up-down.svg | Actions |
| star | star.svg | Status |
| stop | square.svg | Media |
| sun | sun.svg | Files and objects |
| tag | tag.svg | Files and objects |
| trash | trash.svg | Actions |
| undo | undo-2.svg | Actions |
| unlock | lock-open.svg | Status |
| upload | upload.svg | Actions |
| user | user.svg | Comms and people |
| users | users.svg | Comms and people |
| video | video.svg | Media |
| volume | volume.svg | Media |
| volume-1 | volume-1.svg | Media |
| volume-2 | volume-2.svg | Media |
| volume-x | volume-x.svg | Media |
| wifi | wifi.svg | Files and objects |
| x | x.svg | Actions |
| x-circle | circle-x.svg | Status |
| zap | zap.svg | Files and objects |
