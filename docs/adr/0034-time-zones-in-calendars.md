# 34. Time zones in calendars

A calendar file writes an hour in five ways. A deadline that is shown one hour late is worse than none.

| In the file | What Quintray does |
| --- | --- |
| `20270114T225900Z` | The world's time. It is shown on the clock of the PC |
| `TZID=Europe/Berlin` | The IANA database, inside Quintray (crate `chrono-tz`) |
| `TZID=W. Europe Standard Time` | Windows itself knows which IANA zone that is (ICU, part of Windows since 2017) |
| `TZID=Our university`, with a `VTIMEZONE` in the file | The two rules in the file, one for winter and one for summer |
| No zone | The clock on the wall, wherever that is |
| Only a date | That day, everywhere |

- **The library of Windows is loaded when a file needs it.** Microsoft added it in version 1703 of Windows 10. If Quintray were linked with it, nothing at all would start on an older one. Without it, such a zone is one that nobody explains.
- **A zone that nobody explains** counts as the zone of the PC, and Quintray says how many dates that concerns.
- **Repeating happens on the clock on the wall**, and only then is each date moved to the world's time. So a quiz at ten stays at ten when summer time begins. The crate `rrule` works out the dates, without any zone.
- **Two moments a year are odd.** 2:30 does not exist when summer time begins, so it becomes 3:30. When it ends, 2:30 comes twice, and the first one counts. Early is better than late.
- **Repeating stops after 400 days** and after 500 dates for each entry. The next file brings more.
- **The deadline is the beginning of an event**, because portals write a due date as an event without a length. For a "to do", it is the due date.
- **A file is read entry by entry.** The crate `icalendar` refuses a whole file for one damaged line. So Quintray cuts the file into its entries first, and a damaged one only costs itself.
- **The same file twice changes nothing.** The `UID` says which entry is which. What is missing in a newer file stays, because portals only write the next weeks.
