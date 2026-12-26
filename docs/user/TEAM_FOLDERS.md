# Team folders: one list of servers for the whole team

**Settings › Teams** shares a folder of sessions with your colleagues. It goes through a folder that the team already has: a
network share, Nextcloud, Dropbox, OneDrive or a git checkout. There is no account and no server of ours, and it is off until you
make or join a team.

Everybody signs in with their own password or key. **Secrets are never shared.**

New in this version. **Not tried yet:** a Samba share between Windows and
Linux, a git server, and the cloud apps. It isn't available in portable mode, and on Linux you need a keychain (Secret Service) to
make a team or to edit. Reading needs none.

## Before you start: who can read the folder

The files are plain text, one per session, so that git can show what changed. **Whoever can open the folder can read the names,
addresses and jump hosts in it.** Use a folder that only the team can open, never a public git host.

## Make a team

1. **Make a team…** and choose the folder.
2. Give the team and yourself a name. MyXterm makes a key for you and keeps it in the keychain of this computer.
3. A folder with the team's name appears in your session list. Put sessions into it.
4. In Settings › Teams each of them has a **Publish** button. Nothing goes out before you press it.
5. **Copy the invitation** and send it to your colleagues on a way you trust, such as a chat you already use. It holds no secret.
   Don't put it into the folder itself: its use is to prove that the folder is the right one.

Add a **second owner**, or your own second computer. Without an owner's key nobody can change the list of people any more.

## Join a team

**Join a team…**, choose the folder, paste the invitation. If you like, give your user name at the hosts: it is used where the team
gives none, and stays on your computer.

Without an invitation you can join too, but then nobody has proved that this is your team. The page keeps saying so until you paste
an invitation or type the code that an owner reads to you, and AI agents get none of its sessions.

## What is shared, and what never is

| Shared | Only when you tick it, each time | Never |
|---|---|---|
| Name, folder, type (SSH, Mosh, Telnet, RDP, VNC, web), host, port, jump hosts, environment, the PROD mark, web address, terminal type, compression, keep-alive, connect timeout | User name, notes, what stands after `?` in a web address | Passwords, keys, one-time codes, start commands, proxy commands, environment variables, port forwards, agent and X11 forwarding, shared RDP folders, looks, session logs, notes for AI agents |

Notes that look as if they held a password stay on your computer even when you tick them. Don't rely on that: read them first.

Not offered yet: local shells, serial lines, FTP, S3, and sessions that go through a proxy, a gateway or another session.

If your `~/.ssh/config` turns a name into another address, the others would end up elsewhere. MyXterm says so and offers to publish
the real address. If your config adds a way of its own (`ProxyJump`, `ProxyCommand`), write it into the session as a jump host first.

## Your own part

You can add to a session of the team what you like: your sign-in, a start command, port forwards, a colour. It stays yours, also when
the team changes the session.

If you change something that is shared, such as the port, the page says that your session differs from the team. **Use the team's**
goes back to theirs. If you may edit, you can publish yours instead.

Deleting a session of the team only hides it for you. **Bring it here** gets it back.

The team's PROD mark can't be taken off on your computer.

## The two questions

**The first time** you connect to a new session, MyXterm shows where it leads and who signed it. Press **Connect** if that is right.

**When the team has moved a session** to another host, port, jump host or type, it shows the old and the new place and asks:

- **Use the new place**: everything you had added that would give the new host power goes off for this session: the saved password,
  agent and X11 forwarding, the start command, port forwards and more. The question names each. **Put it back on** in
  Settings › Teams brings it back once you have made sure.
- **Connect to the old one**: nothing changes.
- **Cancel**.

Nothing is chosen beforehand. There is no way around the questions: opening a whole folder, workspaces, running a command on several
hosts, tunnels and AI agents leave such a session out until you have opened it yourself.

If you don't expect a change, ask the colleague whose name is shown, not by answering in the folder but by voice or chat.

## Changes that wait in the page

Most changes come in by themselves. The status bar says **Teams: 2 to review** when some wait for you:

- a session leads to another place;
- a new session has the name of one you know, but leads elsewhere;
- a session would no longer count as PROD, or would be guarded less;
- the team changed something you had changed too;
- a session was removed that is PROD or that you had added something to;
- very many came at once.

## People

| | Owner | Editor | Everybody else |
|---|---|---|---|
| Uses the sessions | yes | yes | yes |
| Publishes and removes sessions | yes | yes | no |
| Changes the list of people | yes | no | no |

To let somebody edit: they press **I want to edit** and send you the line they get. You paste it and press **Add as editor**. Compare
the short code of the key with them.

To stop somebody: **Take off…**. Their changes don't count any more, for everybody, as soon as the new list has arrived. What came from
them and you had taken is signed again by you; the rest is listed. **Take away their access to the folder too.** What they know, and
what is on their computer, stays with them. In git it also stays in the history.

When the **owners** change, every member is asked once. Ask an owner you know before you agree.

If all owners' keys are lost, somebody makes the team again in the same folder and sends new invitations. Your sessions and what you
added stay; places that differ ask.

## What somebody who can write to the folder can do

Without a key: hide or delete files, or hold back updates. Your sessions stay as they are, and the page says when the last change came.
They can't change a session, put an old one back unnoticed, or write anywhere outside the folder.

With an editor's key, for example from a stolen computer: add new sessions, and propose changes. A known session can't be sent
elsewhere without your answer. A new one with a harmless name can lead to a foreign host, which is why the first connection asks.
Read the address.

## Leave

**Leave the team…** asks whether to keep the sessions as your own. Those you never opened go in any case. Nothing in the folder is
changed. If you are on the list of people, ask an owner to take you off.

## If something is wrong

| It says | What to do |
|---|---|
| Its folder can't be read now | Connect the share or start the cloud app. If the folder has moved, **Choose folder…**. Your sessions work as before |
| Somebody changed it meanwhile | Look at the change, then publish yours again if it is still right |
| Two versions, unsigned, or older than what you have | Usually a conflict of a cloud app or of git. An editor presses **Publish my version again** |
| The list of people is gone or damaged | The one MyXterm knows still holds. An owner presses **Put my list back** |
| Another team is in this folder | If your team was made again, join it with the new invitation. Otherwise ask |

With git, MyXterm never runs git: pull and push as you are used to. When git reports a conflict in a session file, take one side
whole; a mixture isn't signed.

Cloud apps that keep files only online download them at the first look.
