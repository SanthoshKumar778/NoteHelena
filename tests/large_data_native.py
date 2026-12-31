"""Measure native Linux IPC and dashboard startup on a repeatable SQLite profile."""
from datetime import date, timedelta
import json
import os
from pathlib import Path
import sqlite3
import time
import uuid

import native_desktop as desktop
from native_desktop import ROOT, close_window, finished_close, js, request, see, start, wait

REPOSITORY = Path(__file__).resolve().parents[1]
COUNT = 50_000
TODAY = date.fromisoformat(os.environ.get("NOTEHELENA_BENCH_DATE", date.today().isoformat()))
HISTORY_DAYS = 900
END = TODAY + timedelta(days=1)


def fixture():
    profile = str(uuid.uuid4())
    directory = ROOT / "profiles" / profile
    directory.mkdir(parents=True)
    (ROOT / "active-profile").write_text(profile)
    with sqlite3.connect(directory / "notehelena.sqlite3") as connection:
        connection.execute("PRAGMA foreign_keys=ON")
        for migration in sorted((REPOSITORY / "src-tauri/migrations").glob("*.sql")):
            connection.executescript(migration.read_text())
            version = int(migration.name.split("_")[0])
        connection.execute(f"PRAGMA user_version={version}")
        days = [(TODAY - timedelta(days=offset)).isoformat() for offset in range(HISTORY_DAYS)]
        ends = [END.isoformat(), *days[:-1]]
        categories = ["Work", "Learning", "Home", "Health", "Planning"]
        descriptions = [
            f"{label} project notes. " + (
                "Capture decisions, review the source material, compare progress, and record next actions. "
            ) * (4 + number) for number, label in enumerate(categories)
        ]
        connection.executemany(
            """INSERT INTO calendar_events (id,title,description,activity_date,category,completed,
                start_date,end_date,created_at,updated_at) VALUES (?,?,?,?,?,?,?,?,?,?)""",
            (
                (str(uuid.UUID(int=index + 1)), f"{categories[index % 5]} activity {index}",
                 descriptions[index % 5] + (" Uniqueword." if index % 400 == 0 else ""),
                 days[index % HISTORY_DAYS], categories[index % 5], index % 4 != 0,
                 days[index % HISTORY_DAYS], ends[index % HISTORY_DAYS], index, index)
                for index in range(COUNT)
            ),
        )
        habit_ids = [str(uuid.UUID(int=100_000 + number)) for number in range(24)]
        connection.executemany(
            "INSERT INTO habits VALUES (?,?,'','',?)",
            ((key, f"Habit {index}", days[-1]) for index, key in enumerate(habit_ids)),
        )
        connection.executemany(
            "INSERT INTO habit_schedule_revisions VALUES (?,?,'daily',127,0)",
            ((key, days[-1]) for key in habit_ids),
        )
        connection.executemany(
            "INSERT INTO habit_completions VALUES (?,?,?)",
            ((key, day, "missed" if index % 13 == 0 else "completed")
             for key in habit_ids for index, day in enumerate(days) if index % 5 != 0),
        )
        goals = [str(uuid.UUID(int=200_000 + number)) for number in range(32)]
        connection.executemany(
            "INSERT INTO goals VALUES (?,?,'','','in_progress',25,?,NULL,1,1)",
            ((key, f"Goal {index}", days[-1]) for index, key in enumerate(goals)),
        )
        connection.executemany(
            "INSERT INTO goal_achievements(goal_id,occurred_at) VALUES (?,?)",
            ((goals[index % len(goals)], (TODAY - timedelta(days=index % HISTORY_DAYS)
                                         - date(1970, 1, 1)).days * 86_400_000 + 43_200_000)
             for index in range(7200)),
        )
    return directory / "notehelena.sqlite3"


def dashboard_ready():
    see("Recorded today")
    see("Habits completed".lower())


def measure():
    day = TODAY.isoformat()
    month = TODAY.replace(day=1)
    next_month = (month + timedelta(days=32)).replace(day=1)
    filters = {"search": "review", "start": None, "end": None, "category": None,
               "completed": None, "tagIds": [], "sort": "newest", "cursor": None}
    data = {"today": day, "start": month.isoformat(), "end": next_month.isoformat(), "filter": filters}
    return request(desktop.session + "/execute/async", {
        "script": """
        const [inputs, done] = arguments;
        const invoke = window.__TAURI_INTERNALS__.invoke;
        const {today,start,end,filter} = inputs;
        (async () => {
          const results = {};
          async function sample(label, execute) {
            const times = [];
            let value;
            for (let i = 0; i < 8; i++) {
              const begin = performance.now();
              value = await execute();
              if (i) times.push(performance.now() - begin);
            }
            times.sort((a, b) => a - b);
            results[label] = {medianMs: times[3], maxMs: times[6],
              bytes: new TextEncoder().encode(JSON.stringify(value)).length};
            return value;
          }
          const dashboard = await sample("dashboard", () => invoke("get_dashboard_overview", {today, anchor:today, grain:"week"}));
          if (dashboard.allTime.completed + dashboard.allTime.pending !== 50000) throw new Error("Wrong fixture");
          await sample("calendar", () => inputs.optimized
            ? invoke("calendar_window", {start,end,day:today})
            : invoke("list_activities",{start,end}));
          await sample("dashboardHabits", () => invoke(inputs.optimized ? "today_habits" : "list_habits",{today}));
          const page = await sample("historyBroad", () => invoke("search_history",{filter}));
          if (page.records.length !== 40 || !page.next) throw new Error("Missing first page");
          const next = await sample("historyPage2", () => invoke("search_history",{filter:{...filter,cursor:page.next}}));
          if (next.records.some(entry => page.records.some(first => first.activity.id === entry.activity.id))) throw new Error("Duplicate result");
          await sample("historySelective", () => invoke("search_history",{filter:{...filter,search:"uniqueword"}}));
          await sample("analyticsYear", () => invoke("get_activity_report",{request:{today,timeZone:"UTC",selection:{kind:"preset",anchor:today,grain:"year"}}}));
          await sample("analyticsFull", () => invoke("get_activity_report",{request:{today,timeZone:"UTC",selection:{kind:"custom",start:"2000-01-01",end:today}}}));
          done({results});
        })().catch(error => done({error: error.message ?? error}));
        """,
        "args": [{**data, "optimized": os.environ.get("NOTEHELENA_BENCH_OPTIMIZED") == "1"}],
    })


database = fixture()
if output := os.environ.get("NOTEHELENA_BENCH_FIXTURE"):
    # Optional copy for inspecting query plans outside the timed desktop run.
    Path(output).write_bytes(database.read_bytes())

boot = time.perf_counter()
desktop.session = start()
dashboard_ready()
first = (time.perf_counter() - boot) * 1000
wait(lambda: (
    list((ROOT / "backups").glob("NoteHelena-automatic-*.zip")) and
    "Automatic backup verified" in (ROOT / "logs" / "NoteHelena.log").read_text()
), "Initial backup did not finish")
close_window()
finished_close(1)

samples = []
reports = []
for attempt in range(2, 5):
    boot = time.perf_counter()
    desktop.session = start()
    dashboard_ready()
    samples.append(round((time.perf_counter() - boot) * 1000))
    response = measure()
    assert "error" not in response, response
    reports.append(response["results"])
    close_window()
    finished_close(attempt)

print(json.dumps({"activityCount": COUNT, "days": HISTORY_DAYS, "firstDashboardMs": round(first),
                  "warmDashboardMs": samples, "ipcRuns": reports}, indent=2))
