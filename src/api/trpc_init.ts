import type { Context } from './context';
import { TRPCError, initTRPC } from '@trpc/server';
import transformer from './transformer';

export const t = initTRPC.context<Context>().create({
  transformer
});

export const publicProcedure = t.procedure;

/** Signed in and has some access (admin, adder or viewer). */
export const protectedProcedure = publicProcedure.use(async function isAuthed({
  next,
  ctx: { user, access, cookie }
}) {
  if (!user || !access) throw new TRPCError({ code: 'UNAUTHORIZED' });
  return next({
    ctx: { user, access, cookie }
  });
});

/** Can add records (admin or adder). */
export const protectedAdderProcedure = protectedProcedure.use(async function isAdder({
  next,
  ctx
}) {
  if (ctx.access !== 'admin' && ctx.access !== 'adder')
    throw new TRPCError({ code: 'FORBIDDEN', message: 'Not allowed to add records' });
  return next({ ctx });
});

/** Can edit/approve/delete records (auth-server admins only). */
export const protectedAdminProcedure = protectedProcedure.use(async function isAdmin({
  next,
  ctx
}) {
  if (ctx.access !== 'admin')
    throw new TRPCError({ code: 'UNAUTHORIZED', message: 'Not a Admin User' });
  return next({ ctx });
});
