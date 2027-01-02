/**
 * Redacts common credentials, tokens, cookies, inline env secrets, and private key blocks
 * from logs before sending snippets to AI Copilot.
 */
export function sanitizeLogsForAi(text: string): string {
  if (!text || typeof text !== 'string') return text;

  return text
    // PEM private key blocks
    .replace(
      /-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z0-9 ]*PRIVATE KEY-----/g,
      '[REDACTED_PRIVATE_KEY]',
    )
    // HTTP/HTTPS URL credentials
    .replace(/(https?:\/\/)[^\s\/:@]+:[^\s\/@]+@/gi, '$1***:***@')
    .replace(/(https?:\/\/)[^\s\/]+@/gi, '$1***@')
    // Database / broker URI credentials
    .replace(
      /\b(mysql|postgresql|postgres|mongodb|mongodb\+srv|redis|rediss|amqp|amqps|mssql):\/\/([^:\s/]*):([^\s/@]+)@/gi,
      '$1://$2:***@',
    )
    // Authorization headers (Bearer / Basic / Token)
    .replace(/((?:proxy-)?authorization["']?\s*[:=]\s*["']?(?:bearer|basic|token)\s+)[^\s"',;]+/gi, '$1***')
    // Cookie / Set-Cookie headers
    .replace(/((?:set-)?cookie["']?\s*[:=]\s*["']?)[^\r\n"']+/gi, '$1***')
    // JSON-style secret fields: "password": "value"
    .replace(
      /("(?:password|passwd|pwd|pass|secret|client_secret|api_?key|access_?key|access_?token|refresh_?token|auth_?token|private_?key|token|credential|authorization)"\s*:\s*)"(?:\\.|[^"\\])*"/gi,
      '$1"***"',
    )
    // Query string / inline KEY=VALUE secrets anywhere on a line (not just first `=`)
    .replace(
      /(\b(?:[A-Z0-9_]*?(?:PASSWORD|PASSWD|PASS|PWD|SECRET|TOKEN|API_?KEY|PRIVATE_?KEY|ACCESS_?KEY|CREDENTIAL|AUTH_?KEY)|(?:password|passwd|pwd|pass|secret|access_token|refresh_token|auth_token|api_?key|client_secret|token|key))=)(?:"[^"]*"|'[^']*'|[^\s&;"',}]+)/gi,
      '$1***',
    )
    // CLI flags like redis-cli -a secret or --password secret / --token=secret
    .replace(/(\b(?:redis-cli\b[^\n]*?\s-a|--password|--passwd|--token|--api-?key|--secret)(?:=|\s+))(?:"[^"]*"|'[^']*'|[^\s]+)/gi, '$1***')
    // Known token prefixes (GitHub, GitLab, OpenAI, Slack, AWS)
    .replace(/\b(ghp|gho|ghu|ghs|ghr)_[a-zA-Z0-9]{20,255}\b/g, '$1_***')
    .replace(/\bgithub_pat_[a-zA-Z0-9_]{20,255}\b/g, 'github_pat_***')
    .replace(/\bglpat-[a-zA-Z0-9\-_]{16,255}\b/g, 'glpat-***')
    .replace(/\bsk-(?:proj-)?[a-zA-Z0-9\-_]{20,255}\b/g, 'sk-***')
    .replace(/\bxox[abprs]-[a-zA-Z0-9\-]{10,255}\b/g, 'xox-***')
    .replace(/\bAKIA[0-9A-Z]{16}\b/g, 'AKIA***')
    // JWTs (header.payload.signature)
    .replace(/\beyJ[a-zA-Z0-9_-]{8,}\.[a-zA-Z0-9_-]{8,}\.[a-zA-Z0-9_-]{8,}\b/g, '[REDACTED_JWT]');
}
