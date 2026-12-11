import { Hono } from 'hono';
import { z } from 'zod';
import bcrypt from 'bcryptjs';
import crypto from 'crypto';
import { db } from '../db/index.js';
import { users, refreshTokens } from '../db/schema.js';
import { eq } from 'drizzle-orm';
import { generateToken } from '../middleware/auth.js';

export const authRouter = new Hono();

const REFRESH_TOKEN_TTL_MS = 365 * 24 * 60 * 60 * 1000;

function hashRefreshToken(token: string): string {
  return crypto.createHash('sha256').update(token).digest('hex');
}

async function issueRefreshToken(userId: string): Promise<string> {
  const raw = crypto.randomBytes(32).toString('hex');
  const now = Date.now();
  await db.insert(refreshTokens).values({
    id: crypto.randomUUID(),
    userId,
    tokenHash: hashRefreshToken(raw),
    expiresAt: new Date(now + REFRESH_TOKEN_TTL_MS).toISOString(),
    createdAt: new Date(now).toISOString(),
  });
  return raw;
}

const registerSchema = z.object({
  email: z.string().email(),
  password: z.string().min(8),
});

const loginSchema = z.object({
  email: z.string().email(),
  password: z.string(),
});

const refreshSchema = z.object({
  refreshToken: z.string().min(1),
});

authRouter.post('/register', async (c) => {
  const body = await c.req.json().catch(() => null);
  const result = registerSchema.safeParse(body);
  if (!result.success) {
    return c.json({ error: 'INVALID_INPUT', details: result.error.format() }, 400);
  }

  const { email, password } = result.data;

  const existingList = await db.select().from(users).where(eq(users.email, email)).limit(1);
  if (existingList.length > 0) {
    return c.json({ error: 'USER_EXISTS', message: 'Email is already registered' }, 409);
  }

  const userId = crypto.randomUUID();
  const salt = crypto.randomBytes(32).toString('hex');
  const passwordHash = await bcrypt.hash(password, 10);

  await db.insert(users).values({
    id: userId,
    email,
    passwordHash,
    salt,
    createdAt: new Date().toISOString(),
  });

  const token = generateToken(userId, email);
  const refreshToken = await issueRefreshToken(userId);

  return c.json({
    userId,
    email,
    salt,
    token,
    refreshToken,
  }, 201);
});

authRouter.post('/login', async (c) => {
  const body = await c.req.json().catch(() => null);
  const result = loginSchema.safeParse(body);
  if (!result.success) {
    return c.json({ error: 'INVALID_INPUT', details: result.error.format() }, 400);
  }

  const { email, password } = result.data;
  const userList = await db.select().from(users).where(eq(users.email, email)).limit(1);
  if (userList.length === 0) {
    return c.json({ error: 'INVALID_CREDENTIALS', message: 'Invalid email or password' }, 401);
  }

  const user = userList[0];
  const valid = await bcrypt.compare(password, user.passwordHash);
  if (!valid) {
    return c.json({ error: 'INVALID_CREDENTIALS', message: 'Invalid email or password' }, 401);
  }

  const token = generateToken(user.id, user.email);
  const refreshToken = await issueRefreshToken(user.id);

  return c.json({
    userId: user.id,
    email: user.email,
    salt: user.salt,
    token,
    refreshToken,
  });
});

authRouter.post('/refresh', async (c) => {
  const body = await c.req.json().catch(() => null);
  const result = refreshSchema.safeParse(body);
  if (!result.success) {
    return c.json({ error: 'INVALID_INPUT', details: result.error.format() }, 400);
  }

  const tokenHash = hashRefreshToken(result.data.refreshToken);
  const deleted = await db
    .delete(refreshTokens)
    .where(eq(refreshTokens.tokenHash, tokenHash))
    .returning({ userId: refreshTokens.userId, expiresAt: refreshTokens.expiresAt });

  if (deleted.length === 0) {
    return c.json({ error: 'UNAUTHORIZED', message: 'Invalid refresh token' }, 401);
  }

  const record = deleted[0];
  if (new Date(record.expiresAt).getTime() <= Date.now()) {
    return c.json({ error: 'UNAUTHORIZED', message: 'Refresh token expired' }, 401);
  }

  const userList = await db.select().from(users).where(eq(users.id, record.userId)).limit(1);
  if (userList.length === 0) {
    return c.json({ error: 'UNAUTHORIZED', message: 'User not found' }, 401);
  }

  const user = userList[0];
  const token = generateToken(user.id, user.email);
  const refreshToken = await issueRefreshToken(user.id);

  return c.json({
    userId: user.id,
    email: user.email,
    salt: user.salt,
    token,
    refreshToken,
  });
});

authRouter.post('/logout', async (c) => {
  const body = await c.req.json().catch(() => null);
  const result = refreshSchema.safeParse(body);
  if (!result.success) {
    return c.json({ error: 'INVALID_INPUT', details: result.error.format() }, 400);
  }

  await db.delete(refreshTokens).where(eq(refreshTokens.tokenHash, hashRefreshToken(result.data.refreshToken)));
  return c.json({ ok: true });
});
