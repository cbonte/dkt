# Freshness

A page can tell when it was changed and read, and a site can check that it was read lately.

A `page` annotation gives the days a page was changed and read.

```
<!-- site: page updated=2026-01-02 reviewed=2026-03-04 -->
```

| Key        | Meaning                                   |
| ---------- | ----------------------------------------- |
| `updated`  | the day the page was last changed         |
| `reviewed` | the day the page was last read end to end |

A date is written `YYYY-MM-DD`.  
The built-in themes show both days under the page.  
A template reads them as `page.updated` and `page.reviewed`.

`stale_after` in `[lint]` is a number of days.  
The check reports a page whose `reviewed` day, or its `updated` day when it has no review, is older.  
A page with no date is not reported.  
`page-stale` in `disable` turns the check off.
