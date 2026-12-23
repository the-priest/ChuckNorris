---
name: wordpress
description: "Repair, speed up, secure and extend WordPress: white screen, hacked site, slow pages, plugins and themes. Use for anything that runs on WordPress or WooCommerce."
license: MIT
metadata:
  title: WordPress
  group: code
  credit: Chuck
  files: wp-config.php
  errors: there has been a critical error on this website, error establishing a database connection
  when: wordpress/woocommerce/elementor/wp admin/gutenberg/wp cli
---

# WordPress

**Backup first, always**: files *and* database, on another machine, before the first change (`wp db export`, `tar czf wp-content.tgz wp-content wp-config.php`). Bigger things on a copy (staging; many hosts have a button). `wp` (WP-CLI) does nearly everything from the terminal: `wp --info`, `wp plugin list`, `wp core verify-checksums`.

## White page, "critical error"

1. The mail WordPress sent to the admin holds a link to recovery mode and names the plugin.
2. In `wp-config.php`: `WP_DEBUG true`, `WP_DEBUG_LOG true`, `WP_DEBUG_DISPLAY false`; then read `wp-content/debug.log`. Turn it off later.
3. All plugins off (`wp plugin deactivate --all`, or rename the folder `plugins`), one by one back on. Then the theme.
4. "Error establishing a database connection": credentials in `wp-config.php`, database down, disk full.
5. Too little memory: `WP_MEMORY_LIMIT 256M`. After an update: does the PHP version fit?
6. Redirect in circles: `wp option get siteurl` and `home`, HTTPS behind a proxy. Only subpages 404: save the permalinks once.

## Hacked

Signs: strange redirects, pages in foreign languages on Google, unknown admins, mails being sent.

1. Take it offline (maintenance page), copy everything as evidence.
2. All passwords: hosting, FTP, database, all admins; new keys (`wp config shuffle-salts`): that throws everybody out.
3. `wp core verify-checksums`, `wp plugin verify-checksums --all`: what differs is suspicious. **Core and plugins new from the source, not cleaned**: `wp core download --force --skip-content`. PHP files in `uploads` don't belong there: `find wp-content/uploads -name '*.php'`. Look for `eval(base64_decode`, `@include`, in `wp-config.php`, `.htaccess`, `mu-plugins`, and cron jobs (`wp cron event list`).
4. Database: unknown admins, scripts in posts and options.
5. **Which door?** Mostly an old plugin or a pirated theme. Without closing it they're back tomorrow. An old clean backup is often the quicker way, then update everything at once.
6. Google Search Console: ask for a review. Were customers' data there? Then there may be a duty to report within 72 hours (GDPR).

## Slow

Measure first (```skill performance```). Usual order: page cache (hosting's own, or one plugin, not three) › pictures (WebP, right size, not 4000 px) › page builders and sliders › plugins that load everywhere (Query Monitor shows them) › newest PHP with OPcache › object cache (Redis) for shops › `wp_options` with megabytes of autoload › cheap hosting.

## Extend it

Not in the theme's own files: a **child theme**, or a small plugin of one's own. One file in `wp-content/plugins/opening-hours/opening-hours.php` with the header comment, then hooks (`add_action`, `add_shortcode`, `register_block_type`). Always: names with a prefix; input `sanitize_text_field`; output `esc_html`, `esc_attr`, `esc_url`; `$wpdb->prepare`; forms with nonce **and** `current_user_can`. Plugin Check before it goes out.

## So that it stays well

Updates by themselves for small versions and for plugins you trust; few plugins, those with a date from this year; admins with two-factor; a backup elsewhere each night; somebody who looks once a month. Tell them who that will be.
