# Connect anything

Reshell can show events, tasks and notes from anywhere: a calendar on the web, a file on this computer, or a file that a program,
a script or an assistant writes for you. You connect it once. Every skin that may see it shows it from then on, such as `tasks` and `calendar`.

Open Reshell's control panel, then "Connections". Type a name if you want one, then sign in, paste an address or choose a file.

## Sign in with Google

This shows every calendar that is ticked in Google Calendar, and what is still to do in Google Tasks. Nothing is changed there.

Google wants to know which program asks. So make a project of your own there once. It takes about ten minutes and costs nothing. The words on Google's pages can differ a little.

1. Open [Google's page for personal projects](https://console.cloud.google.com/auth/overview/personal) and make a new project there. **Choose "Personal"**: then only you can use it, there is no review
   and no warning, and the sign-in does not end after 7 days. Google lets you choose this only once, when the project is new.
2. Switch on two things in this project: the [Google Calendar API](https://console.cloud.google.com/apis/library/calendar-json.googleapis.com) and the [Google Tasks API](https://console.cloud.google.com/apis/library/tasks.googleapis.com).
3. Under "Clients", create a client of the kind "Desktop app", and download its JSON file.
4. In Reshell, click "Sign in with Google", then "Choose its file". Afterwards you can delete the file.
5. Your browser opens. Sign in there and allow it. Reshell never sees your password.

- Google lets you untick single things. Then Reshell shows the rest, and says what is missing. "Sign in again" asks once more.
- When Google says no, the page says why. If one of the two things above is not switched on, "Put it right" opens Google's page for it. Switch it on, wait a few minutes, then click "Read again".
- Events are there from 180 days ago until 400 days ahead. Reshell reads them every 15 minutes while a skin shows them, and [at once](#read-it-now) when you want.
- The key to your account is encrypted for your Windows account, goes to Google only, and is never shown.
- **When you remove the connection, Reshell gives the key back.** Google then ends everything that it has given to this project. If you have connected the same Google account twice, sign in again with the other one.
- You can take the access back at Google as well, in your [Google account](https://myaccount.google.com/connections).

Another service that has a sign-in needs one small file: [describe a service](SERVICES.md).

## A calendar on the web

A calendar has an address of its own that ends in `.ics`. Copy it there, then click "Paste its address" in Reshell.

| Calendar | Where its address is |
|---|---|
| Google | On the web: Settings, your calendar on the left, "Integrate calendar", "Secret address in iCal format". A work or school account may not have it. [Google's page](https://support.google.com/calendar/answer/37648) |
| Outlook.com | On the web: Settings, Calendar, "Shared calendars", "Publish a calendar", then the ICS link. [Microsoft's page](https://support.microsoft.com/en-us/outlook/share-your-calendar-in-outlook-com) |
| iCloud | Share the calendar and switch on "Public Calendar". Its link begins with `webcal://`, which works too |
| Others | Look for "iCal", "ICS" or "subscribe" |

- **Whoever has this address can read the calendar**, so treat it like a password. Reshell keeps it encrypted for your Windows account, sends it only to
  its own server, and never shows it again. You see the name of the server only. If an address has got into the wrong hands, make a new one where the calendar is.
- Reshell reads it every 15 minutes while a skin shows it. [At once](#read-it-now) works too. Some calendars are slow to put changes behind this
  address, and it can take hours until they are there.
- It is read and never changed. To move an event, open the calendar itself.

## Read it now

You have changed something in your calendar and do not want to wait. There are two ways:

- **In `calendar`, click the round arrow** beside the name of the month. It reads everything that is connected, and all skins show what came. It is faint until everything has answered. When it has another colour, something did not answer.
- **In the control panel**, under "Connections", "Read again" reads that one only, and says what is wrong with it.

## A file

Click "Choose a file". Reshell looks every 3 seconds whether the file has changed, while a skin shows it. It can be one of two kinds, and what is in it says which:

- **iCalendar**, which most calendar programs can save (`.ics`).
- **JSON** in the form below. Every program and every script can write it.

## Write your own

This is all of it. Save it as `my.json`, or any other name, and connect the file:

```json
{
  "items": [
    { "kind": "task", "title": "Paint the boat", "day": "2027-01-03" },
    { "kind": "task", "title": "Order rope", "done": true },
    { "kind": "note", "title": "The lamp needs a small bulb" },
    {
      "id": "race-2027",
      "kind": "event",
      "title": "Boat race",
      "text": "Bring the flag.",
      "place": "The lake",
      "day": "2027-06-19",
      "last": "2027-06-20",
      "time": "10:00",
      "until": "16:30"
    }
  ]
}
```

| Name | What it is | Needed |
|---|---|---|
| `kind` | "event", "task" or "note" | yes |
| `title` | What it is called, up to 500 letters | yes |
| `day` | The day, written as `2027-01-03`. Of a task: when it has to be done | for an event |
| `last` | Its last day, when it takes more than one | |
| `time`, `until` | When it begins and ends, written as `14:30`, on the clock of this computer. Without them it is all day | |
| `text` | More about it, up to 5,000 letters | |
| `place` | Where it is | |
| `done` | true for a task that is done | |
| `id` | A name that stays the same when the rest changes. Then a skin can move it to its new place, and not drop it and bring in another one | |

- The list can also stand alone, without `items` around it: `[ { ... }, { ... } ]`.
- Other names are ignored, so a file that has more in it works as well.
- An entry with a mistake is left out and the others are shown. "Connections" says how many were left out, and what is wrong with the first of them.
- **Write a new file and then give it the old one's name.** Otherwise Reshell may see one that is half written. It then says so until its next look.
- The same JSON works from an address on the web, or on this computer, such as `http://localhost:8085/items.json`.

**To let an assistant do it**, give it this page and say what you want, such as: "Write a script that turns my list of films into this file."

## What Reshell keeps itself

Tasks and notes that you write in a skin are in `items.toml` in `%LOCALAPPDATA%\Reshell`. They belong to you and not to the skin, so all skins show the same ones, and
they stay when a skin goes. You can change the file by hand: Reshell reads it again before each change. The names in it are those of the table above.

## In a skin

A skin never learns where something comes from, apart from the name that you gave the connection. How to show, add and tick off:
[events, tasks and notes](SKIN-SETTINGS.md#events-tasks-and-notes-from--items).
For something that is no event, task or note, such as the weather or a price, a skin reads JSON by itself: [web](SKIN-SETTINGS.md#web-from--web).

## Limits

- 50 connections, 8 MB for each, and 20,000 entries in one. A list in a skin ends at 500.
- Only `https://`. This computer and devices at home may use `http://`, with their port. A server that sends Reshell on to another host is not followed.
- What happens again and again works by day, week, month and year, with exceptions. Rules for hours or numbered weeks are shown on their first day only.
- A task that comes again and again in a calendar is there once.
- A time zone that a calendar names and does not explain counts as the clock of this computer.
- Links in events are left out, because anybody can send you an invitation.
- Microsoft has no sign-in yet. Its calendars work with their address, and its tasks do not.
- What is connected cannot be changed from Reshell.
