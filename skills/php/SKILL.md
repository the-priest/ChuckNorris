---
name: php
description: "Write and repair PHP: modern PHP 8, Composer, Laravel and Symfony, old scripts brought up to date, white pages found out. Use for .php files and PHP errors."
license: MIT
metadata:
  title: PHP and Laravel
  group: code
  credit: Chuck
  files: "*.php, composer.json"
  errors: "php fatal error, php parse error, php warning"
  when: "php/laravel/symfony/composer install/composer json/eloquent/artisan/phpunit/php-fpm"
---

# PHP

(For WordPress: ```skill wordpress```.)

## First

`php -v` **on the command line and in the web server** (they may differ), `composer.json` (`require.php`), the framework and its version. Then: `php -l file.php`, `composer install`, `php artisan about`.

## White page, error 500

It says why, only not to you: `tail` the log (`storage/logs/laravel.log`, `/var/log/php*-fpm.log`, `/var/log/nginx/error.log`). On your own machine `display_errors=1`; **never** on the real one. Then in this order: missing extension (`php -m`), rights on `storage` and `cache`, `.env` missing or cached (`php artisan config:clear`), memory, version.

## Modern

- `declare(strict_types=1);`, types on everything, `readonly`, `enum`, `match`, constructor promotion, `?->`, `===` instead of `==`.
- PSR-4 with Composer instead of `require` everywhere. Formatter (Pint, PHP-CS-Fixer), PHPStan from level 5 upwards, Pest or PHPUnit.
- Arrays with fixed keys become small classes.

## Safe, without exception

- Database only with **prepared statements** (PDO, Eloquent). A variable in the SQL text is a hole, also "only a number".
- Output through `htmlspecialchars($x, ENT_QUOTES)`; in Blade `{{ }}`, `{!! !!}` only for what you made yourself.
- `password_hash` / `password_verify`. CSRF token on every form. After signing in `session_regenerate_id(true)`.
- Uploads: check the kind by its content, a name of your own, outside the web folder. `include $_GET[…]`, `unserialize`, `eval`, `extract`: out.
- The web server points at `public/`, not at the project: else `.env` can be read by everybody.

## Laravel

- Thin controllers, validation in form requests, permission in policies, mass assignment with `$fillable`.
- `with('comments')` against hundreds of queries (`Model::preventLazyLoading()` while building shows them).
- Slow or fallible things (mail, pictures, other services) into a queue; the worker has to be started again after each version.
- On the real server: `config:cache`, `route:cache`, `migrate --force`, `APP_DEBUG=false`. After `config:cache` `env()` works only in `config/`.

## Old PHP

Don't write it anew. Get it running in a container with its old version, write down with a few requests what it does now, then upwards one version at a time: Rector does most of it (`vendor/bin/rector process --dry-run`), PHPStan finds the rest. Usual breaks: `mysql_*` is gone, `each`, `create_function`, reading undefined variables and keys, order of arguments, dynamic properties (8.2). First of all: close the SQL holes. ```skill legacy-code```.
