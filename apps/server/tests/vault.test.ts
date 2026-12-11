import { describe, it, expect, beforeEach } from 'vitest';
import { app } from '../src/app.js';
import crypto from 'crypto';

describe('BOBA Server Auth & Vault Sync Tests', () => {
  const testEmail = `user_${Date.now()}@test.com`;
  const testPassword = 'SecretMasterPassword123!';
  let authToken = '';
  let refreshToken = '';
  let userSalt = '';

  it('1. should register a new user and return JWT + refreshToken + Salt', async () => {
    const res = await app.request('/api/auth/register', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ email: testEmail, password: testPassword }),
    });

    expect(res.status).toBe(201);
    const data = await res.json();
    expect(data).toHaveProperty('userId');
    expect(data).toHaveProperty('salt');
    expect(data).toHaveProperty('token');
    expect(data).toHaveProperty('refreshToken');
    authToken = data.token;
    refreshToken = data.refreshToken;
    userSalt = data.salt;
  });

  it('2. should reject duplicate registration', async () => {
    const res = await app.request('/api/auth/register', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ email: testEmail, password: testPassword }),
    });

    expect(res.status).toBe(409);
  });

  it('3. should login successfully with correct credentials', async () => {
    const res = await app.request('/api/auth/login', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ email: testEmail, password: testPassword }),
    });

    expect(res.status).toBe(200);
    const data = await res.json();
    expect(data.token).toBeDefined();
    expect(data.refreshToken).toBeDefined();
    expect(data.salt).toBe(userSalt);
    authToken = data.token;
    refreshToken = data.refreshToken;
  });

  it('4. should get empty vault on initial sync', async () => {
    const res = await app.request('/api/vault', {
      headers: { Authorization: `Bearer ${authToken}` },
    });

    expect(res.status).toBe(200);
    const data = await res.json();
    expect(data.version).toBe(0);
    expect(data.encryptedData).toBeNull();
  });

  it('5. should save encrypted vault blob with expectedVersion = 0', async () => {
    const mockEncryptedData = Buffer.from('AES256GCM_ENCRYPTED_PAYLOAD_TEST').toString('base64');
    const checksum = crypto.createHash('sha256').update(mockEncryptedData).digest('hex');

    const res = await app.request('/api/vault', {
      method: 'PUT',
      headers: {
        'Content-Type': 'application/json',
        Authorization: `Bearer ${authToken}`,
      },
      body: JSON.stringify({
        expectedVersion: 0,
        encryptedData: mockEncryptedData,
        checksum,
      }),
    });

    expect(res.status).toBe(200);
    const data = await res.json();
    expect(data.version).toBe(1);
  });

  it('6. should reject PUT if expectedVersion conflicts (Concurrency Control)', async () => {
    const mockEncryptedData = Buffer.from('NEW_PAYLOAD').toString('base64');
    const checksum = crypto.createHash('sha256').update(mockEncryptedData).digest('hex');

    // Expected version 0, but current version in DB is already 1
    const res = await app.request('/api/vault', {
      method: 'PUT',
      headers: {
        'Content-Type': 'application/json',
        Authorization: `Bearer ${authToken}`,
      },
      body: JSON.stringify({
        expectedVersion: 0,
        encryptedData: mockEncryptedData,
        checksum,
      }),
    });

    expect(res.status).toBe(409);
    const data = await res.json();
    expect(data.error).toBe('VERSION_CONFLICT');
    expect(data.currentVersion).toBe(1);
  });

  it('7. should fetch updated vault blob', async () => {
    const res = await app.request('/api/vault', {
      headers: { Authorization: `Bearer ${authToken}` },
    });

    expect(res.status).toBe(200);
    const data = await res.json();
    expect(data.version).toBe(1);
    expect(data.encryptedData).toBe(Buffer.from('AES256GCM_ENCRYPTED_PAYLOAD_TEST').toString('base64'));
  });

  it('8. should rotate refreshToken and issue a working new JWT', async () => {
    const prevRefresh = refreshToken;
    const res = await app.request('/api/auth/refresh', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ refreshToken: prevRefresh }),
    });

    expect(res.status).toBe(200);
    const data = await res.json();
    expect(data.token).toBeDefined();
    expect(data.refreshToken).toBeDefined();
    expect(data.refreshToken).not.toBe(prevRefresh);

    authToken = data.token;
    refreshToken = data.refreshToken;

    const replayRes = await app.request('/api/auth/refresh', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ refreshToken: prevRefresh }),
    });
    expect(replayRes.status).toBe(401);

    const vaultRes = await app.request('/api/vault', {
      headers: { Authorization: `Bearer ${authToken}` },
    });
    expect(vaultRes.status).toBe(200);
  });

  it('9. should revoke refreshToken on logout', async () => {
    const logoutRes = await app.request('/api/auth/logout', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ refreshToken }),
    });
    expect(logoutRes.status).toBe(200);

    const refreshAfterLogout = await app.request('/api/auth/refresh', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ refreshToken }),
    });
    expect(refreshAfterLogout.status).toBe(401);
  });
});
