# fornthulani documentation

A step-by-step guide, from installing Rust to running a large API with a
Vue.js frontend in production. Read it in order the first time; later,
jump to the chapter you need.

If you know Laravel, keep the [Laravel cheat sheet](22-laravel-cheatsheet.md)
open in another tab.

## Getting started

1. [Installation](01-installation.md): Rust, the `fornthulani` CLI, a database
2. [Your first API in 10 minutes](02-first-project.md): a blog API with login, posts and ownership rules
   (for a longer, complete project see the [taskboard tutorial](23-tutorial-taskboard.md))
3. [Project structure](03-project-structure.md): what every generated file does
4. [Configuration and secrets](04-configuration.md): `fornthulani.toml`, `.env`, environment variables

## The basics

5. [Routing](05-routing.md): routes, parameters, groups, `/api/v1`, middleware
6. [Controllers, requests and responses](06-controllers.md)
7. [Validation](07-validation.md): form requests and rules
8. [Database and models](08-database-models.md): queries, relations, pagination, transactions
9. [Migrations and seeders](09-migrations-seeders.md)

## Security

10. [Authentication (JWT login)](10-authentication.md)
11. [Authorization: policies and gates](11-authorization-policies.md)
12. [Security checklist](12-security.md)

## Going further

13. [Observers: on create, on update, ...](13-observers.md)
14. [Jobs, queues, chains and the scheduler](14-jobs-queues.md)
15. [Logging](15-logging.md)
16. [Using a Vue.js (or any) frontend](16-frontend-vue.md)
17. [Testing](17-testing.md)
18. [Deployment, Docker and microservices](18-deployment.md)
19. [Structuring a large project](19-large-projects.md)
20. [Writing your own plugin](20-plugins.md)
21. [Troubleshooting](21-troubleshooting.md)
22. [Laravel cheat sheet](22-laravel-cheatsheet.md)

## Complete example

23. [Tutorial: build "taskboard" from zero](23-tutorial-taskboard.md): a full
    project step by step (users, projects, tasks, ownership, policies,
    observers, jobs, a daily schedule, tests with curl). The finished code
    is in [`examples/taskboard`](../examples/taskboard/README.md).

## Reference

Every type, method, option and command, in tables. Use these chapters
when you need the exact name or default.

24. [Model types](24-model-types.md): every field type, its SQL per database, Rust type, cast and rule
25. [Schema and migrations](25-reference-schema-migrations.md): columns, indexes, foreign keys, commands
26. [Models and queries](26-reference-models-queries.md): every query method, relations, pagination, errors
27. [Validation rules](27-reference-validation.md): every rule, messages, custom rules
28. [HTTP](28-reference-http.md): requests, responses, status codes, errors, router, middleware, server limits
29. [Authentication and security](29-reference-auth-security.md): JWT, passwords, API keys, rate limits, sessions, CSRF
30. [Jobs, queues and scheduling](30-reference-jobs.md): every job option, worker, cron expressions
31. [Policies and observers](31-reference-policies-observers.md): abilities, decisions, gates, model events
32. [Configuration and commands](32-reference-config-cli.md): every setting, environment variable and command
33. [Glossary](33-glossary.md)

There is also the whole guide in one file:
[fornthulani-complete-guide.md](fornthulani-complete-guide.md) (for
printing, offline reading or searching).

## Conventions in this guide

- `$` lines are run in a terminal; the `$` itself is not typed.
- `cargo run -- <command>` runs a command of **your app** (like
  `php artisan <command>`). `fornthulani <command>` runs the generator.
- File paths are relative to your project folder.
- Every example was run against SQLite, PostgreSQL and MariaDB.
