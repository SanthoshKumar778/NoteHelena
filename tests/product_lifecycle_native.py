"""Exercise milestone editing, retained achievements and next-day habits in Tauri."""
from datetime import date, timedelta
import sqlite3
import uuid

import native_desktop as desktop
from native_desktop import ROOT, click_nav, close_window, field, finished_close, ipc, js, page, press, see, start, wait


def call(command, args):
    result = ipc(command, args)
    assert "error" not in result, result
    return result["value"]


def sql(statement, params=()):
    with sqlite3.connect(database) as connection:
        return connection.execute(statement, params).fetchall()


def create_goal(title, milestones):
    identifier = str(uuid.uuid4())
    call("create_goal", {"input": {"id": identifier, "title": title, "description": "",
                                   "category": "", "startDate": today, "targetDate": None,
                                   "milestones": milestones}})
    return identifier


def goal_action(title, action):
    wait(lambda: js("""
      const [title, action] = arguments;
      const goal = [...document.querySelectorAll('main li')].find(
        item => item.querySelector('h3')?.textContent === title);
      const button = [...(goal?.querySelectorAll('button') ?? [])].find(
        button => !button.disabled && button.textContent.trim() === action);
      if (!button) return false;
      button.click();
      return true;
    """, title, action), f"{action} for {title}")


desktop.session = start()
see("workspace.")
pointer = (ROOT / "active-profile").read_text().strip()
database = ROOT / "profiles" / pointer / "notehelena.sqlite3"
today = date.today().isoformat()
tomorrow = (date.today() + timedelta(days=1)).isoformat()

goal = create_goal("Plan a project", ["Draft", "Review", "Obsolete"])
first = sql("SELECT id FROM goal_milestones WHERE goal_id=? AND position=0", (goal,))[0][0]
call("set_goal_progress", {"goalId": goal, "milestoneId": first, "completed": True})
original_completion = sql("SELECT completed_at FROM goal_milestones WHERE id=?", (first,))[0][0]
achieved = create_goal("Finish review", [])
for completed in (True, False, True):
    call("set_goal_progress", {"goalId": achieved, "milestoneId": None, "completed": completed})

click_nav("Goals")
page("Goals")
goal_action("Plan a project", "Edit goal")
field("Milestone 1", "Draft renamed")
press("Move milestone 1 down")
press("Remove milestone 3")
see("Remove 1 saved milestone")
assert js("""
    const confirm = [...document.querySelectorAll('form label')].find(
      node => node.textContent.includes("Remove 1 saved milestone"));
    confirm?.querySelector('input').click();
    return !!confirm;
""")
press("Add milestone")
field("Milestone 3", "Publish")
press("Save goal")
wait(lambda: sql("SELECT label FROM goal_milestones WHERE goal_id=? ORDER BY position", (goal,))
     == [("Review",), ("Draft renamed",), ("Publish",)], "Milestone changes were not saved")
assert sql("SELECT completed_at FROM goal_milestones WHERE id=?", (first,)) == [(original_completion,)]

goal_action("Finish review", "Delete goal")
see("Recorded goal completions stay in Analytics.")
press("Confirm delete goal")
wait(lambda: sql("SELECT id FROM goals WHERE id=?", (achieved,)) == [], "Goal still exists")
assert sql("SELECT count(*) FROM goal_achievements WHERE goal_id=?", (achieved,)) == [(2,)]

habit = str(uuid.uuid4())
call("save_habit", {"input": {"id": habit, "name": "Stretch", "description": "", "category": "",
                            "frequency": "daily", "startDate": today, "days": []},
                    "today": today, "create": True})
# Re-enter the workspace to fetch the newly seeded habit.
click_nav("Dashboard")
page("Dashboard")
see("Stretch")
click_nav("Goals")
page("Goals")
see("Stretch")
press("Pause habit")
see("Paused from")
assert sql("SELECT effective_date,paused FROM habit_schedule_revisions WHERE habit_id=? ORDER BY effective_date",
           (habit,)) == [(today, 0), (tomorrow, 1)]
click_nav("Dashboard")
page("Dashboard")
press("Complete Stretch")
see("1 of 1 habits completed")
click_nav("Goals")
page("Goals")
press("Habit history")
press("Clear log")
wait(lambda: sql("SELECT status FROM habit_completions WHERE habit_id=?", (habit,)) == [], "Log was not cleared")
press("Mark missed")
wait(lambda: sql("SELECT status FROM habit_completions WHERE habit_id=?", (habit,)) == [("missed",)],
     "Today must remain correctable after scheduling a pause")

click_nav("Analytics")
page("Analytics")
see("Distinct goals completed")
assert js("""
    const entries = [...document.querySelectorAll('dt')];
    return ['Completion events', 'Distinct goals completed'].map(
      label => entries.find(node => node.textContent === label)?.nextElementSibling.textContent);
""") == ["2", "1"]
see("Current goal progress")
# Validate that the chart cap does not truncate the report data.
with sqlite3.connect(database) as connection:
    for index in range(20):
        year, month = 2019 + index // 12, index % 12 + 1
        start = date(year, month, 1)
        end = start + timedelta(days=1)
        connection.execute(
            "INSERT INTO calendar_events (id,title,description,category,activity_date,completed,"
            "start_date,end_date,created_at,updated_at) VALUES (?,'Fixture','','',?,1,?,?,1,1)",
            (str(uuid.uuid4()), start.isoformat(), start.isoformat(), end.isoformat()),
        )
assert js("""
    const select = document.querySelector('[aria-label="Report date range"] select');
    select.value = 'custom';
    select.dispatchEvent(new Event('change', {bubbles:true}));
    return select.value === 'custom';
""")
field("From", "2019-01-01")
field("Through", "2020-08-31")
press("Apply range")
see("Productivity report")
press("Monthly", '[aria-label="Chart grouping"]')
see("Latest 18 months with recorded activity")
see("The tables and CSV cover the full selected period.")
assert js("""
    const summary = [...document.querySelectorAll('summary')]
      .find(element => element.textContent === 'Monthly activity summary');
    return summary?.parentElement.querySelectorAll('tbody tr').length;
""") == 20
close_window()
finished_close(1)
assert sql("SELECT count(*) FROM goal_achievements WHERE goal_id=?", (achieved,)) == [(2,)]
print("Passed native milestone edit/reorder/removal, retained goal metrics, and next-day habit correction.")
