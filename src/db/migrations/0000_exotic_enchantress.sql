CREATE TYPE "public"."rent_type" AS ENUM('rent', 'electricity');--> statement-breakpoint
CREATE TABLE "others" (
	"key" varchar(20) PRIMARY KEY NOT NULL,
	"value" text NOT NULL
);
--> statement-breakpoint
CREATE TABLE "rent_data" (
	"id" serial PRIMARY KEY NOT NULL,
	"amount" integer NOT NULL,
	"month" char(7) NOT NULL,
	"created_at" timestamp with time zone DEFAULT now() NOT NULL,
	"updated_at" timestamp with time zone NOT NULL,
	"date" date NOT NULL,
	"user_id" text NOT NULL,
	"rent_type" "rent_type" DEFAULT 'rent' NOT NULL,
	CONSTRAINT "rent_data_month_format_check" CHECK ("rent_data"."month" ~ '^[0-9]{4}-[0-9]{2}$')
);
--> statement-breakpoint
CREATE TABLE "user_permissions" (
	"user_id" text PRIMARY KEY NOT NULL,
	"role" text NOT NULL,
	"created_at" timestamp with time zone DEFAULT now() NOT NULL
);
--> statement-breakpoint
CREATE TABLE "verification_requests" (
	"id" integer PRIMARY KEY NOT NULL
);
--> statement-breakpoint
ALTER TABLE "verification_requests" ADD CONSTRAINT "verification_requests_id_rent_data_id_fk" FOREIGN KEY ("id") REFERENCES "public"."rent_data"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
CREATE INDEX "rent_data_date_index" ON "rent_data" USING btree ("date");--> statement-breakpoint
CREATE INDEX "rent_data_month_index" ON "rent_data" USING btree ("month");