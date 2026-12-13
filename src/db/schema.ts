import {
  pgTable,
  serial,
  date,
  varchar,
  integer,
  text,
  char,
  pgEnum,
  index,
  timestamp,
  check
} from 'drizzle-orm/pg-core';
import { relations, sql } from 'drizzle-orm';

/*
 * Users live in the shared auth server's database (PUBLIC_BETTER_AUTH_URL), so the
 * `user_id` columns below hold its user ids but cannot carry a cross-database FK.
 */

export const rentTypeEnum = pgEnum('rent_type', ['rent', 'electricity']);

export const rent_data = pgTable(
  'rent_data',
  {
    id: serial().primaryKey(),
    amount: integer().notNull(),
    month: char({ length: 7 }).notNull(), // YYYY-MM
    created_at: timestamp({ withTimezone: true }).notNull().defaultNow(),
    updated_at: timestamp({ withTimezone: true })
      .notNull()
      .$onUpdate(() => new Date()),
    date: date({ mode: 'string' }).notNull(),
    user_id: text().notNull(), // auth server user id
    rent_type: rentTypeEnum().default('rent').notNull()
  },
  ({ date, month }) => [
    index().on(date),
    index().on(month),
    check('rent_data_month_format_check', sql`${month} ~ '^[0-9]{4}-[0-9]{2}$'`)
  ]
);

export const others = pgTable('others', {
  key: varchar({ length: 20 }).primaryKey(),
  value: text().notNull()
});

export const verification_requests = pgTable('verification_requests', {
  id: integer()
    .primaryKey()
    .references(() => rent_data.id, { onDelete: 'cascade' })
});

/**
 * Access for non-admin users. Auth-server admins (`role: 'admin'`) have full access and
 * are the only ones who can approve records, so they need no row here.
 * - `adder`: view + add records (additions need admin approval)
 * - `viewer`: view only
 */
export const user_permissions = pgTable('user_permissions', {
  user_id: text().primaryKey(), // auth server user id
  role: text().$type<'adder' | 'viewer'>().notNull(),
  created_at: timestamp({ withTimezone: true }).notNull().defaultNow()
});

/* The relations defined below are only for the `query` API of drizzle */

export const dataRelation = relations(rent_data, ({ one }) => ({
  verification_request: one(verification_requests)
}));

export const verificationRelation = relations(verification_requests, ({ one }) => ({
  rent_data: one(rent_data, { fields: [verification_requests.id], references: [rent_data.id] })
}));
