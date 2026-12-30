# Describe a service

With "Sign in with ..." Reshell reads events, tasks and notes from an account. Which service that is, stands in one small file.
Google comes with Reshell, and its file is [google.toml](../crates/service/services/google.toml). You can write one for another service yourself, or let an assistant do it with this page.

Save it as `boats.toml`, or any other name, in the folder `%LOCALAPPDATA%\Reshell\services`. Then open "Connections" in the control panel again, and its button is there.
A mistake in the file is named under the buttons.

The service has to know OAuth 2.0 for programs on a computer: a page in the browser, a way back to this computer, and PKCE. Most large ones do. Its answers have to be JSON.

## An example

```toml
name = "Boats"
about = "Trips and jobs of the club. Make a client under Settings, Programs."
register = "https://boats.example.org/settings/programs"

[sign_in]
allow = "https://boats.example.org/oauth/allow"
token = "https://boats.example.org/oauth/token"
withdraw = "https://boats.example.org/oauth/revoke"
back = "http://127.0.0.1"
secret = true
client_file = "installed"
scopes = ["offline"]
extra = { prompt = "consent" }

[refused]
reason = ["error.code"]
says = ["error.message"]
link = ["error.help"]
hosts = ["boats.example.org"]

[[refused.known]]
reasons = ["no_api"]
means = "off"
why = "The club has not switched this on for you. Do it under Settings, Programs"

[[refused.known]]
reasons = ["busy"]
means = "often"
why = "The club was asked too often. Reshell tries again later by itself"

[[read]]
what = "Trips"
kind = "event"
needs = ["trips.read"]
hint = "Is your membership still valid?"
days = [180, 400]
from = "https://api.example.org/calendars/{list}/trips?after={from}&before={to}"
rows = "items"
next = "nextPageToken"
page = "pageToken"

[read.lists]
from = "https://api.example.org/calendars"
rows = "items"
id = "id"
only = "selected"

[read.take]
id = "id"
title = "name"
text = "about"
place = "harbour"
start = "from.time"
end = "to.time"
day = "from.day"
before = "to.day"

[[read]]
what = "Jobs"
kind = "task"
needs = ["jobs.read"]
from = "https://api.example.org/jobs"

[read.take]
id = "id"
title = "name"
day = "due"
last = "due_last"
done = "state"
done_is = "finished"
```

## At the top

| Name | What it is | Needed |
|---|---|---|
| `name` | What the button says after "Sign in with" | yes |
| `about` | What the person has to do before the first sign-in | |
| `register` | The page where a client is made | |

## `[sign_in]`

| Name | What it is | Needed |
|---|---|---|
| `allow` | The page in the browser on which the person says yes | yes |
| `token` | Where a key is given for that yes, and later a new one | yes |
| `withdraw` | Where a key is given back when the connection is removed | |
| `back` | `http://127.0.0.1` or `http://localhost`, as the service wants it, and a path if it needs one. Reshell adds a port, another one each time | yes |
| `secret` | true when its clients for desktop programs have a secret | |
| `client_file` | Where the client stands in the JSON file that the service gives out. Reshell looks there for `client_id` and `client_secret` | |
| `scopes` | What to ask for besides what the reads need, such as a key that lasts | |
| `extra` | More for the address of the page, as texts | |

## `[[read]]`, one for each kind of thing

| Name | What it is | Needed |
|---|---|---|
| `what` | What it is called in messages | yes |
| `kind` | "event", "task" or "note" | yes |
| `needs` | The scopes without which it cannot be read. The person can say no to some of them, and then the rest still works | |
| `hint` | What to look at when the service does not let Reshell in and gives no reason that Reshell can read, see [below](#refused-why-it-does-not-let-reshell-in) | |
| `from` | Its address. `{from}` and `{to}` become times such as `2027-01-03T00:00:00Z`, and `{list}` one of the lists below. They can only stand after the host | yes |
| `days` | Days before and after today, for `{from}` and `{to}`. Without it 180 and 400 | |
| `rows` | Where the list is in the answer, such as "items". Without it the answer is the list | |
| `next`, `page` | Where the answer names its next page, and what the address calls it | |

`[read.lists]` is for a service with several lists, such as calendars. `from` and `rows` are the same as above, `id` is what goes into `{list}`, and with `only` just those count where
that is true.

`[read.take]` says where each thing stands in an entry. Points lead further in: "start.date" is `date` in `start`.

| Name | What stands there | Needed |
|---|---|---|
| `id`, `title` | A name that stays the same, and what it is called | yes |
| `text`, `place` | More about it, and where it is | |
| `start`, `end` | Times such as `2027-01-03T10:00:00+01:00`. Without a zone they are in UTC | an event needs `start` or `day` |
| `day` | A day such as `2027-01-03`. A time after it is ignored | |
| `last`, `before` | The last day, or the day after the last one, as most calendars say it | |
| `done` | true for a task that is done, or a text | |
| `done_is` | The text in `done` that means that it is done | |

## `[refused]`, why it does not let Reshell in

All of it is optional. A service that says no with the number 401, 403 or 429 mostly says why in its answer. This tells Reshell where to look and what it means, so the page
"Connections" says that in place of a guess. Points lead further in as above, and a number is a place in a list: "error.details.0.reason".

| Name | What it is | Needed |
|---|---|---|
| `reason` | Where the short word for the reason can stand. All of these places are looked at | with `known` |
| `says` | Where a sentence for people can stand. It is shown when no reason is known. The first place with one counts | |
| `link` | Where the address of a page can stand on which it can be put right. The first one that is allowed counts | |
| `hosts` | The hosts to which such a link may lead, such as `boats.example.org` | with `link` |

`[[refused.known]]`, one for all reasons that mean the same:

| Name | What it is | Needed |
|---|---|---|
| `reasons` | The words, exactly as the service writes them. The first `known` with one of them counts | yes |
| `means` | What it is, see below | yes |
| `why` | What to tell the person, in your own words | yes |

| `means` | When | What Reshell does |
|---|---|---|
| `off` | Something has to be switched on at the service | Shows the rest, and has a button for the link |
| `permission` | The person or the service has not allowed it | Shows the rest, and offers another sign-in, and the link if there is one |
| `often` | It was asked too often | Keeps the last answer, and tries again later by itself. 429 always means this |

What the service says is shown as plain text of up to 200 letters. Addresses, long words and long numbers in it are left out, and all of it when a key or your client is in it. A link needs `https://`. It
is opened in your browser only when you click its button, and its host gets no key from Reshell.

## What Reshell sees to

- You sign in at the service, in your browser. Reshell never sees your password.
- The key to the account goes only to the hosts in the file. Reshell encrypts it for your Windows account and ties it to exactly these hosts. When the file names other ones, you have to sign in again.
- Addresses need `https://`. Only this computer, `localhost`, can do without, to try things out.
- Accounts are only read.

**Use only files from people you trust.** Whoever writes one decides where the key to your account goes.

## Limits

- 50 descriptions of your own, 64 KB each. One cannot stand in the place of one that comes with Reshell.
- 100 lists, 50 pages of each, and 20,000 entries in one account.
