import test from 'node:test';
import assert from 'node:assert/strict';
import {
  parseWireguardStatus,
  parseIpv4Subnet,
  parseIpv6Subnet,
  parseServerSubnets,
  parseIpv6ToBigInt,
  bigIntToIpv6,
  canonicalizeIpHost,
  buildSudoParts,
  getNextAvailableIp,
  getNextAvailableIpv6,
  getNextAvailableClientAddress,
  generateClientConfigFile,
  parseAddPeerOutput,
  buildWireguardStatusCheckCommand,
  buildInstallWireguardScript,
  buildOptimizeWireguardNetworkScript,
  normalizeMtu,
  normalizeKeepalive,
  buildAddPeerCommand,
  buildTogglePeerEnabledCommand,
  buildUpdatePeerCommand,
  buildRotatePeerKeyCommand,
  parseRotatePeerOutput,
  buildListBackupsCommand,
  parseBackupList,
  buildCreateBackupCommand,
  buildDownloadBackupCommand,
  parseBackupBase64,
  buildDeleteBackupCommand,
  buildRestoreBackupCommand,
  buildRestoreFromFileCommand,
  buildRestoreFromBase64Command,
  buildHealthCheckCommand,
  parseHealthCheckOutput,
  parseTransferBytes,
  formatBytes,
  buildResolvePeerConfigCommand,
  buildDeletePeerCommand,
  buildServiceControlCommand,
  buildUninstallWireguardScript,
  buildWireguardLogsCommand,
  buildPeerLogsCommand,
  buildEnableDynamicDebugCommand,
  buildWireguardLiveStreamCommand,
  buildPeerLiveStreamCommand,
  suggestNextInterfaceName,
  suggestUnusedSubnet,
  extractClientCommentName,
  formatSudoPrefix,
} from '../app/utils/wireguardManager.ts';
import { isValidWgInterfaceName } from '../app/utils/shellSafe.ts';

test('formatSudoPrefix returns correct prefix', () => {
  assert.equal(formatSudoPrefix(false), '');
  assert.match(formatSudoPrefix(true), /sudo/);
  assert.match(formatSudoPrefix(true, 'secret123'), /secret123/);
});

test('parseWireguardStatus parses installed, active, server info, and peers', () => {
  const sampleOutput = `
---WG_CHECK_START---
INSTALLED=true
interface: wg0
  public key: mHbEi78oO2/MQAnFsPumxiVjibw14iQL9h8aZGq6BiQ=
  private key: (hidden)
  listening port: 51820

peer: itHpBwvWMyBd3XJOZK2lKj5HZS9UqIPF/4dJrFzSPPQ=
  endpoint: 182.1.2.3:55123
  allowed ips: 10.99.0.2/32
  latest handshake: 1 minute, 12 seconds ago
  transfer: 2.14 MiB received, 10.82 MiB sent

peer: peer2PubKeyHere1234567890abcdef=
  allowed ips: 10.99.0.3/32
  latest handshake: 5 days ago
  transfer: 100 B received, 200 B sent

---WG_CONF_START---
[Interface]
Address = 10.99.0.1/24
ListenPort = 51820
PrivateKey = ABCPrivateKeyXYZ

### Client: laptop-budi
[Peer]
PublicKey = itHpBwvWMyBd3XJOZK2lKj5HZS9UqIPF/4dJrFzSPPQ=
AllowedIPs = 10.99.0.2/32

### Client: phone-andi
[Peer]
PublicKey = peer2PubKeyHere1234567890abcdef=
AllowedIPs = 10.99.0.3/32
---WG_CHECK_END---
  `;

  const parsed = parseWireguardStatus(sampleOutput);

  assert.equal(parsed.isInstalled, true);
  assert.equal(parsed.isActive, true);
  assert.equal(parsed.interfaceName, 'wg0');
  assert.equal(parsed.serverPublicKey, 'mHbEi78oO2/MQAnFsPumxiVjibw14iQL9h8aZGq6BiQ=');
  assert.equal(parsed.serverPrivateKey, 'ABCPrivateKeyXYZ');
  assert.equal(parsed.serverAddress, '10.99.0.1/24');
  assert.equal(parsed.listenPort, 51820);
  assert.equal(parsed.peers.length, 2);

  const peer1 = parsed.peers.find(p => p.name === 'laptop-budi');
  assert.ok(peer1);
  assert.equal(peer1.publicKey, 'itHpBwvWMyBd3XJOZK2lKj5HZS9UqIPF/4dJrFzSPPQ=');
  assert.equal(peer1.allowedIps, '10.99.0.2/32');
  assert.equal(peer1.endpoint, '182.1.2.3:55123');
  assert.equal(peer1.isActive, true);
  assert.equal(peer1.transferRx, '2.14 MiB received');
  assert.equal(peer1.transferTx, '10.82 MiB sent');

  const peer2 = parsed.peers.find(p => p.name === 'phone-andi');
  assert.ok(peer2);
  assert.equal(peer2.allowedIps, '10.99.0.3/32');
  assert.equal(peer2.isActive, undefined);
});

test('extractClientCommentName handles various WireGuard comment formats', () => {
  assert.equal(extractClientCommentName('### Client hari'), 'hari');
  assert.equal(extractClientCommentName('### Client finance'), 'finance');
  assert.equal(extractClientCommentName('### Client: santara1'), 'santara1');
  assert.equal(extractClientCommentName('### Client Gede_P_Janotama'), 'Gede_P_Janotama');
  assert.equal(extractClientCommentName('# Friendly Name: Kus_Aditya'), 'Kus_Aditya');
  assert.equal(extractClientCommentName('### begin putrii ###'), 'putrii');
  assert.equal(extractClientCommentName('# User: Dea'), 'Dea');
  assert.equal(extractClientCommentName('# Asri_Noviastuti'), 'Asri_Noviastuti');
  assert.equal(extractClientCommentName('# Interface'), null);
  assert.equal(extractClientCommentName('# Address = 10.7.0.1/24'), null);
});

test('parseWireguardStatus parses angristan / wireguard-install format with real usernames', () => {
  const angristanOutput = `
---WG_CHECK_START---
INSTALLED=true
interface: wg0
  public key: 0/fxVeC9Shs0fOOAU+Em41lJo1mzNax4Ba9lZ6yZwkk=
  listening port: 51820

peer: /tcYb2jg/5...HJH34=
  endpoint: 114.122.1.2:48392
  allowed ips: 10.7.0.11/32
  latest handshake: 3 seconds ago
  transfer: 1.16 GiB received, 14.14 GiB sent

peer: P8f3+/Gu1K...jPMhQ=
  endpoint: 180.244.5.6:59123
  allowed ips: 10.7.0.2/32
  latest handshake: 1 minute, 6 seconds ago
  transfer: 1.81 GiB received, 7.08 GiB sent

peer: GedeKey123456789=
  allowed ips: 10.7.0.8/32

---WG_CONF_START---
[Interface]
Address = 10.7.0.1/24
PrivateKey = privkey123
ListenPort = 51820
PostUp = iptables ...
PostDown = iptables ...

### Client hari
[Peer]
PublicKey = P8f3+/Gu1K...jPMhQ=
PresharedKey = psk1
AllowedIPs = 10.7.0.2/32

### Client Gede_P_Janotama
[Peer]
PublicKey = GedeKey123456789=
PresharedKey = psk2
AllowedIPs = 10.7.0.8/32

### Client Dea
[Peer]
PublicKey = /tcYb2jg/5...HJH34=
PresharedKey = psk3
AllowedIPs = 10.7.0.11/32
---WG_CHECK_END---
  `;

  const parsed = parseWireguardStatus(angristanOutput);
  assert.equal(parsed.peers.length, 3);

  const deaPeer = parsed.peers.find(p => p.publicKey === '/tcYb2jg/5...HJH34=');
  assert.ok(deaPeer);
  assert.equal(deaPeer.name, 'Dea');
  assert.equal(deaPeer.allowedIps, '10.7.0.11/32');
  assert.equal(deaPeer.isActive, true);

  const hariPeer = parsed.peers.find(p => p.publicKey === 'P8f3+/Gu1K...jPMhQ=');
  assert.ok(hariPeer);
  assert.equal(hariPeer.name, 'hari');
  assert.equal(hariPeer.allowedIps, '10.7.0.2/32');

  const gedePeer = parsed.peers.find(p => p.publicKey === 'GedeKey123456789=');
  assert.ok(gedePeer);
  assert.equal(gedePeer.name, 'Gede_P_Janotama');
  assert.equal(gedePeer.allowedIps, '10.7.0.8/32');
});

test('parseWireguardStatus handles when wireguard is not installed or down', () => {
  const notInstalled = `
---WG_CHECK_START---
INSTALLED=false
WG_DOWN
---WG_CONF_START---
---WG_CHECK_END---
  `;
  const p1 = parseWireguardStatus(notInstalled);
  assert.equal(p1.isInstalled, false);
  assert.equal(p1.isActive, false);
  assert.equal(p1.peers.length, 0);

  const installedButDown = `
---WG_CHECK_START---
INSTALLED=true
WG_DOWN
---WG_CONF_START---
[Interface]
Address = 10.99.0.1/24
ListenPort = 51820
PrivateKey = MYPRIVKEY

### Client: user-1
[Peer]
PublicKey = KEY123
AllowedIPs = 10.99.0.2/32
---WG_CHECK_END---
  `;
  const p2 = parseWireguardStatus(installedButDown);
  assert.equal(p2.isInstalled, true);
  assert.equal(p2.isActive, false);
  assert.equal(p2.serverPrivateKey, 'MYPRIVKEY');
  assert.equal(p2.peers.length, 1);
  assert.equal(p2.peers[0]?.name, 'user-1');
});

test('getNextAvailableIp correctly finds the lowest available host', () => {
  const peers = [
    { name: 'user1', publicKey: 'k1', allowedIps: '10.99.0.2/32' },
    { name: 'user2', publicKey: 'k2', allowedIps: '10.99.0.4/32' },
  ];
  // 10.99.0.3 is skipped, so it should be picked first
  assert.equal(getNextAvailableIp(peers, '10.99.0'), '10.99.0.3/32');

  const peersWith3 = [
    ...peers,
    { name: 'user3', publicKey: 'k3', allowedIps: '10.99.0.3/32' },
  ];
  // 2, 3, 4 are taken, so 5 should be next
  assert.equal(getNextAvailableIp(peersWith3, '10.99.0'), '10.99.0.5/32');
});

test('generateClientConfigFile generates valid WireGuard INI config', () => {
  const conf = generateClientConfigFile({
    name: 'laptop-kerja',
    clientPrivateKey: 'CLIENTPRIVKEY==',
    clientAddress: '10.99.0.2',
    dns: '1.1.1.1, 8.8.8.8',
    serverPublicKey: 'SERVERPUBKEY==',
    serverEndpoint: '103.150.227.17:51820',
    allowedIps: '0.0.0.0/0',
    persistentKeepalive: 25,
  });

  assert.match(conf, /# WireGuard Client: laptop-kerja/);
  assert.match(conf, /\[Interface\]/);
  assert.match(conf, /PrivateKey = CLIENTPRIVKEY==/);
  assert.match(conf, /Address = 10.99.0.2\/32/);
  assert.match(conf, /DNS = 1.1.1.1, 8.8.8.8/);
  assert.match(conf, /\[Peer\]/);
  assert.match(conf, /PublicKey = SERVERPUBKEY==/);
  assert.match(conf, /Endpoint = 103.150.227.17:51820/);
  assert.match(conf, /AllowedIPs = 0.0.0.0\/0/);
  assert.match(conf, /PersistentKeepalive = 25/);
});

test('parseAddPeerOutput parses delimiter string', () => {
  const output = `
line 1
line 2
WG_ADD_PEER_SUCCESS:NAME=laptop_budi|PRIV=mypriv123|PUB=mypub456|IP=10.99.0.2/32
`;
  const parsed = parseAddPeerOutput(output);
  assert.ok(parsed);
  assert.equal(parsed.name, 'laptop_budi');
  assert.equal(parsed.clientPrivateKey, 'mypriv123');
  assert.equal(parsed.clientPublicKey, 'mypub456');
  assert.equal(parsed.clientIp, '10.99.0.2/32');
});

test('command builders contain expected flags and keywords', () => {
  const checkCmd = buildWireguardStatusCheckCommand(true, 'pass');
  assert.match(checkCmd, /sudo/);
  assert.match(checkCmd, /---WG_CHECK_START---/);

  const installScript = buildInstallWireguardScript({
    publicIpOrDomain: '103.150.227.17',
    listenPort: 51820,
    serverAddress: '10.99.0.1/24',
  }, true, 'pass');
  assert.match(installScript, /apt-get install/);
  assert.match(installScript, /net.ipv4.ip_forward=1/);
  assert.match(installScript, /WG_INSTALL_SUCCESS/);

  const addPeerCmd = buildAddPeerCommand({
    name: 'test-device',
    clientIp: '10.99.0.5/32',
  }, false);
  assert.match(addPeerCmd, /### Client: test-device/);
  assert.match(addPeerCmd, /WG_ADD_PEER_SUCCESS/);

  const validPubKey = 'A'.repeat(43) + '=';
  const deletePeerCmd = buildDeletePeerCommand(validPubKey, 'hari', false);
  assert.match(deletePeerCmd, new RegExp(`wg set wg0 peer '${validPubKey}' remove`));
  assert.match(deletePeerCmd, /awk/);
  assert.match(deletePeerCmd, /hari/);

  const stopCmd = buildServiceControlCommand('stop', false);
  assert.match(stopCmd, /wg-quick down/);

  const uninstCmd = buildUninstallWireguardScript(false);
  assert.match(uninstCmd, /rm -f \/etc\/wireguard\/wg0.conf/);

  const logsCmd = buildWireguardLogsCommand(50, true, 'pass');
  assert.match(logsCmd, /journalctl -u wg-quick@wg0/);
  assert.match(logsCmd, /dmesg/);
  assert.match(logsCmd, /wg show wg0/);

  const peerLogsCmd = buildPeerLogsCommand(validPubKey, true, 'pass');
  assert.match(peerLogsCmd, new RegExp(validPubKey));
  assert.match(peerLogsCmd, /dmesg/);

  const debugCmd = buildEnableDynamicDebugCommand(true, 'pass');
  assert.match(debugCmd, /dynamic_debug/);

  const liveServiceCmd = buildWireguardLiveStreamCommand(true, 'pass');
  assert.match(liveServiceCmd, /journalctl -fu wg-quick@wg0/);

  const livePeerCmd = buildPeerLiveStreamCommand(validPubKey, true, 'pass');
  assert.match(livePeerCmd, /wg show wg0/);
  assert.match(livePeerCmd, new RegExp(validPubKey));
});

test('parseIpv4Subnet handles /24, dual-stack, non-/24 CIDRs, non-.1 gateways, and legacy base', () => {
  const s1 = parseIpv4Subnet('10.7.0.1/24');
  assert.equal(s1.gatewayIp, '10.7.0.1');
  assert.equal(s1.networkCidr, '10.7.0.0/24');
  assert.equal(s1.baseSubnet, '10.7.0');
  assert.equal(s1.exampleClientIp, '10.7.0.2/32');

  const dualStack = parseIpv4Subnet('10.7.0.1/24, fd42:42:42::1/64');
  assert.equal(dualStack.gatewayIp, '10.7.0.1');
  assert.equal(dualStack.networkCidr, '10.7.0.0/24');

  const slash25 = parseIpv4Subnet('172.16.5.129/25');
  assert.equal(slash25.networkCidr, '172.16.5.128/25');
  assert.equal(slash25.gatewayIp, '172.16.5.129');
  assert.equal(slash25.exampleClientIp, '172.16.5.130/32');

  const legacy = parseIpv4Subnet('10.99.0');
  assert.equal(legacy.networkCidr, '10.99.0.0/24');
  assert.equal(legacy.gatewayIp, '10.99.0.1');
});

test('getNextAvailableIp derives subnet and skips gateway IP from full server CIDR', () => {
  const peers = [
    { name: 'hari', publicKey: 'k1', allowedIps: '10.7.0.2/32' },
    { name: 'dea', publicKey: 'k2', allowedIps: '10.7.0.4/32' },
    { name: 'other-net', publicKey: 'k3', allowedIps: '10.99.0.3/32' },
  ];
  assert.equal(getNextAvailableIp(peers, '10.7.0.1/24'), '10.7.0.3/32');
  assert.equal(getNextAvailableIp([], '10.7.0.1/24, fd42::1/64'), '10.7.0.2/32');
  // Non-.1 gateway should be skipped
  assert.equal(getNextAvailableIp([], '10.8.0.2/24'), '10.8.0.3/32');
  // /25 upper half
  assert.equal(
    getNextAvailableIp([{ name: 'u1', publicKey: 'k1', allowedIps: '172.16.5.130/32' }], '172.16.5.129/25'),
    '172.16.5.131/32'
  );
});

test('parseAddPeerOutput preserves base64 keys ending in "="', () => {
  const realPriv = 'mHbEi78oO2/MQAnFsPumxiVjibw14iQL9h8aZGq6BiQ=';
  const realPub = 'itHpBwvWMyBd3XJOZK2lKj5HZS9UqIPF/4dJrFzSPPQ=';
  const output = `WG_ADD_PEER_SUCCESS:NAME=laptop_budi|PRIV=${realPriv}|PUB=${realPub}|IP=10.7.0.2/32`;
  const parsed = parseAddPeerOutput(output);
  assert.ok(parsed);
  assert.equal(parsed.clientPrivateKey, realPriv);
  assert.equal(parsed.clientPublicKey, realPub);
  assert.equal(parsed.clientIp, '10.7.0.2/32');
});

test('parseWireguardStatus handles whitespace variations and (none) allowed ips', () => {
  const output = `
---WG_CHECK_START---
INSTALLED=true
interface: wg0
  public key: serverPubKey1234567890123456789012345678901=
  listening port: 51821

peer: peerPubKey123456789012345678901234567890123=
  allowed ips: (none)

---WG_CONF_START---
[Interface]
Address= 10.7.0.1/24
ListenPort  = 51821
PrivateKey = serverPriv

### Client: test
[Peer]
PublicKey = peerPubKey123456789012345678901234567890123=
AllowedIPs = 10.7.0.5/32
---WG_CHECK_END---
  `;
  const parsed = parseWireguardStatus(output);
  assert.equal(parsed.serverAddress, '10.7.0.1/24');
  assert.equal(parsed.listenPort, 51821);
  assert.equal(parsed.peers[0]?.allowedIps, '10.7.0.5/32');
});

test('generateClientConfigFile keeps blank line between [Interface] and [Peer]', () => {
  const conf = generateClientConfigFile({
    name: 'client-1',
    clientPrivateKey: 'PRIV=',
    clientAddress: '10.7.0.2/32',
    serverPublicKey: 'PUB=',
    serverEndpoint: '1.2.3.4:51820',
    allowedIps: '10.7.0.0/24',
  });
  assert.match(conf, /DNS = 1\.1\.1\.1, 8\.8\.8\.8\n\n\[Peer\]/);
  assert.match(conf, /AllowedIPs = 10\.7\.0\.0\/24/);
});

test('piped commands do not break pipes when sudo password is provided', () => {
  const validPubKey = 'A'.repeat(43) + '=';
  const parts = buildSudoParts(true, 'secret');
  assert.equal(parts.sudo, 'sudo ');
  assert.match(parts.auth, /sudo -S -p '' -v/);

  const addCmd = buildAddPeerCommand({ name: 'hari', clientIp: '10.7.0.2/32' }, true, 'secret');
  assert.match(addCmd, /\| sudo tee -a \/etc\/wireguard\/wg0\.conf/);
  assert.doesNotMatch(addCmd, /\| echo 'secret'/);

  const delCmd = buildDeletePeerCommand(validPubKey, 'hari', true, 'secret');
  assert.match(delCmd, /\| sudo sh -c/);
  assert.doesNotMatch(delCmd, /\| echo 'secret'/);

  const dbgCmd = buildEnableDynamicDebugCommand(true, 'secret');
  assert.match(dbgCmd, /\| sudo tee \/sys\/kernel\/debug\/dynamic_debug\/control/);
  assert.doesNotMatch(dbgCmd, /\| echo 'secret'/);

  const peerLogsCmd = buildPeerLogsCommand(validPubKey, true, 'secret', 51821);
  assert.match(peerLogsCmd, /--dport 51821/);
  assert.match(peerLogsCmd, /grep -F ":51821"/);
});

test('PresharedKey (PSK) is parsed, generated in add command, and included in client config', () => {
  const samplePsk = 'pskKey123456789012345678901234567890123456Y=';
  const samplePub = 'pubKey123456789012345678901234567890123456Y=';
  const samplePriv = 'privKey12345678901234567890123456789012345Y=';

  const statusOutput = `
---WG_CHECK_START---
INSTALLED=true
interface: wg0
  public key: serverPubKey1234567890123456789012345678901=
  listening port: 51820

peer: ${samplePub}
  preshared key: (hidden)
  allowed ips: 10.7.0.2/32

---WG_CONF_START---
[Interface]
Address = 10.7.0.1/24
ListenPort = 51820

### Client: hari
[Peer]
PublicKey = ${samplePub}
PresharedKey = ${samplePsk}
AllowedIPs = 10.7.0.2/32
---WG_CHECK_END---
  `;
  const parsed = parseWireguardStatus(statusOutput);
  assert.equal(parsed.peers[0]?.presharedKey, samplePsk);

  // Add peer with PSK enabled (default)
  const addWithPsk = buildAddPeerCommand({ name: 'hari', clientIp: '10.7.0.2/32', usePresharedKey: true }, true, 'secret');
  assert.match(addWithPsk, /C_PSK=\$\(wg genpsk\)/);
  assert.match(addWithPsk, /PresharedKey = CLIENT_PSK_PLACEHOLDER/);
  assert.match(addWithPsk, /preshared-key "\$PSK_TMP"/);
  assert.match(addWithPsk, /\|PSK=\$C_PSK/);

  // Add peer with PSK explicitly disabled
  const addWithoutPsk = buildAddPeerCommand({ name: 'hari', clientIp: '10.7.0.2/32', usePresharedKey: false }, false);
  assert.doesNotMatch(addWithoutPsk, /wg genpsk/);
  assert.doesNotMatch(addWithoutPsk, /PresharedKey =/);

  // Parse output preserves PSK with trailing '='
  const addOut = `WG_ADD_PEER_SUCCESS:NAME=hari|PRIV=${samplePriv}|PUB=${samplePub}|PSK=${samplePsk}|IP=10.7.0.2/32`;
  const parsedAdd = parseAddPeerOutput(addOut);
  assert.equal(parsedAdd?.presharedKey, samplePsk);

  // Generated config includes PresharedKey when provided
  const conf = generateClientConfigFile({
    name: 'hari',
    clientPrivateKey: samplePriv,
    clientAddress: '10.7.0.2/32',
    serverPublicKey: samplePub,
    presharedKey: samplePsk,
    serverEndpoint: '1.2.3.4:51820',
    allowedIps: '10.7.0.0/24',
  });
  assert.match(conf, new RegExp(`PresharedKey = ${samplePsk.replace('+', '\\+')}`));
});

test('Dual-stack IPv6 parsing, allocation, config generation, and install script', () => {
  const dualAddr = '10.7.0.1/24, fd42:42:42::1/64';

  const v6Big = parseIpv6ToBigInt('FD42:0042:0042:0000:0000:0000:0000:0001');
  assert.ok(v6Big !== null);
  assert.equal(bigIntToIpv6(v6Big), 'fd42:42:42::1');
  assert.equal(canonicalizeIpHost('FD42:0042:0042::0002/128'), 'fd42:42:42::2');

  const ipv6Subnet = parseIpv6Subnet(dualAddr);
  assert.ok(ipv6Subnet);
  assert.equal(ipv6Subnet.gatewayIp, 'fd42:42:42::1');
  assert.equal(ipv6Subnet.networkCidr, 'fd42:42:42::/64');
  assert.equal(ipv6Subnet.exampleClientIp, 'fd42:42:42::2/128');
  assert.equal(parseIpv6Subnet('10.7.0.1/24'), null);

  const subnets = parseServerSubnets(dualAddr);
  assert.equal(subnets.splitAllowedIps, '10.7.0.0/24, fd42:42:42::/64');
  assert.equal(subnets.fullAllowedIps, '0.0.0.0/0, ::/0');

  const peers = [
    { name: 'u1', publicKey: 'k1', allowedIps: '10.7.0.2/32, fd42:42:42::2/128' },
    { name: 'u2', publicKey: 'k2', allowedIps: '10.7.0.4/32, fd42:42:42::3/128' },
  ];
  assert.equal(getNextAvailableIpv6(peers, dualAddr), 'fd42:42:42::4/128');
  assert.equal(getNextAvailableClientAddress(peers, dualAddr), '10.7.0.3/32, fd42:42:42::4/128');
  assert.equal(getNextAvailableClientAddress(peers, '10.7.0.1/24'), '10.7.0.3/32');

  // wg set command strips spaces around comma for dual-stack AllowedIPs
  const addDualCmd = buildAddPeerCommand({
    name: 'dual-user',
    clientIp: '10.7.0.3/32, fd42:42:42::4/128',
    usePresharedKey: false,
  }, false);
  assert.match(addDualCmd, /AllowedIPs = 10\.7\.0\.3\/32, fd42:42:42::4\/128/);
  assert.match(addDualCmd, /allowed-ips '10\.7\.0\.3\/32,fd42:42:42::4\/128'/);

  // Client config normalizes bare IPv4 + IPv6
  const conf = generateClientConfigFile({
    name: 'dual-user',
    clientPrivateKey: 'PRIV=',
    clientAddress: '10.7.0.3, fd42:42:42::4',
    serverPublicKey: 'PUB=',
    serverEndpoint: '1.2.3.4:51820',
    allowedIps: subnets.fullAllowedIps,
  });
  assert.match(conf, /Address = 10\.7\.0\.3\/32, fd42:42:42::4\/128/);
  assert.match(conf, /AllowedIPs = 0\.0\.0\.0\/0, ::\/0/);

  // Install script enables IPv6 forwarding and ip6tables for dual-stack
  const installDual = buildInstallWireguardScript({
    publicIpOrDomain: '1.2.3.4',
    serverAddress: dualAddr,
  }, false);
  assert.match(installDual, /net\.ipv6\.conf\.all\.forwarding=1/);
  assert.match(installDual, /sysctl -w net\.ipv6\.conf\.all\.forwarding=1/);
  assert.match(installDual, /ip6tables -A FORWARD -i wg0 -j ACCEPT/);
});

test('status check detects unconfigured server and permission-denied /etc/wireguard', () => {
  const checkCmd = buildWireguardStatusCheckCommand(false);
  assert.match(checkCmd, /command -v wg >/);
  assert.match(checkCmd, /WG_QUICK=true/);
  assert.match(checkCmd, /HAS_CONFIG=true/);
  assert.match(checkCmd, /CONFIG_DENIED=true/);

  const sudoCheckCmd = buildWireguardStatusCheckCommand(true, 'pass');
  assert.match(sudoCheckCmd, /test -d \/etc\/wireguard && ! sudo test -r \/etc\/wireguard/);

  const installedNoConfig = parseWireguardStatus(`
---WG_CHECK_START---
INSTALLED=true
WG_QUICK=true
HAS_CONFIG=false
CONFIG_DENIED=false
WG_DOWN
---WG_CONF_START---
---WG_CHECK_END---
  `);
  assert.equal(installedNoConfig.isInstalled, true);
  assert.equal(installedNoConfig.hasConfig, false);
  assert.equal(installedNoConfig.configAccessDenied, false);

  const denied = parseWireguardStatus(`
---WG_CHECK_START---
INSTALLED=true
WG_QUICK=true
HAS_CONFIG=false
CONFIG_DENIED=true
WG_DOWN
---WG_CONF_START---
---WG_CHECK_END---
  `);
  assert.equal(denied.configAccessDenied, true);
});

test('install script skips reinstall when tools exist, supports pacman/zypper, and checks wg post-install', () => {
  const script = buildInstallWireguardScript({
    publicIpOrDomain: '1.2.3.4',
    serverAddress: '10.99.0.1/24',
  }, true, 'secret');

  assert.match(script, /if ! command -v wg >\/dev\/null 2>&1 \|\| ! command -v wg-quick >\/dev\/null 2>&1; then/);
  assert.match(script, /sudo env DEBIAN_FRONTEND=noninteractive apt-get install/);
  assert.match(script, /command -v pacman/);
  assert.match(script, /command -v zypper/);
  assert.match(script, /ip -6 route show default/);
  assert.match(script, /WG_INSTALL_FAILED: wg atau wg-quick belum tersedia/);
  assert.match(script, /command -v systemctl/);
});

test('buildResolvePeerConfigCommand iterates all standard config paths without find swallowing errors', () => {
  const cmd = buildResolvePeerConfigCommand('laptop-budi', true, 'secret');
  assert.match(cmd, /for f in '\/root\/laptop-budi\.conf' '\/etc\/wireguard\/clients\/laptop-budi\.conf' '\/etc\/wireguard\/laptop-budi\.conf' \/home\/\*\/'laptop-budi\.conf'/);
  assert.match(cmd, /&& break/);
  assert.doesNotMatch(cmd, /find \/home/);
  assert.throws(() => buildResolvePeerConfigCommand('../evil', false));
});

test('multi-interface helpers, client/server mode detection, and wg1 command builders', () => {
  // Validator
  assert.equal(isValidWgInterfaceName('wg0'), true);
  assert.equal(isValidWgInterfaceName('wg1'), true);
  assert.equal(isValidWgInterfaceName('wg-server'), true);
  assert.equal(isValidWgInterfaceName('../wg0'), false);
  assert.equal(isValidWgInterfaceName('-wg0'), false);
  assert.equal(isValidWgInterfaceName('wg 0'), false);
  assert.equal(isValidWgInterfaceName('a'.repeat(16)), false);

  // Suggestions
  assert.equal(suggestNextInterfaceName([]), 'wg0');
  assert.equal(suggestNextInterfaceName(['wg0']), 'wg1');
  assert.equal(suggestNextInterfaceName(['wg0', 'wg1', 'wg3']), 'wg2');
  assert.equal(suggestUnusedSubnet('10.99.0.1/24'), '10.100.0.1/24');
  assert.equal(suggestUnusedSubnet('10.7.0.1/24'), '10.99.0.1/24');

  // Status check & parse with client-mode wg0 + availableInterfaces
  const statusCmd = buildWireguardStatusCheckCommand(true, 'pass', 'wg1');
  assert.match(statusCmd, /TARGET_IFACE=wg1/);
  assert.match(statusCmd, /\/etc\/wireguard\/wg1\.conf/);
  assert.match(statusCmd, /wg show wg1/);

  const clientParsed = parseWireguardStatus(`
---WG_CHECK_START---
TARGET_IFACE=wg0
INSTALLED=true
WG_QUICK=true
INTERFACES=wg1 wg0 wg-client
HAS_CONFIG=true
CONFIG_DENIED=false
WG_DOWN
---WG_CONF_START---
[Interface]
Address = 10.7.0.2/32
PrivateKey = CLIENTPRIVKEY

[Peer]
PublicKey = REMOTEKEY123
Endpoint = 1.2.3.4:51820
AllowedIPs = 10.7.0.0/24
---WG_CHECK_END---
  `);
  assert.equal(clientParsed.mode, 'client');
  assert.deepEqual(clientParsed.availableInterfaces, ['wg0', 'wg1', 'wg-client']);

  const serverParsed = parseWireguardStatus(`
---WG_CHECK_START---
TARGET_IFACE=wg1
INSTALLED=true
HAS_CONFIG=true
WG_DOWN
---WG_CONF_START---
[Interface]
Address = 10.99.0.1/24
ListenPort = 51821
PrivateKey = SRVPRIV
---WG_CHECK_END---
  `);
  assert.equal(serverParsed.mode, 'server');
  assert.equal(serverParsed.interfaceName, 'wg1');

  // All builders respect interfaceName=wg1
  const validPubKey = 'A'.repeat(43) + '=';
  assert.match(
    buildInstallWireguardScript({ interfaceName: 'wg1', publicIpOrDomain: '1.2.3.4', serverAddress: '10.99.0.1/24', listenPort: 51821 }, false),
    /\/etc\/wireguard\/wg1\.conf/
  );
  assert.match(
    buildAddPeerCommand({ interfaceName: 'wg1', name: 'laptop', clientIp: '10.99.0.2/32' }, false),
    /wg set wg1 peer/
  );
  assert.match(
    buildDeletePeerCommand(validPubKey, 'laptop', false, undefined, 'wg1'),
    /\/etc\/wireguard\/wg1\.conf/
  );
  assert.match(
    buildServiceControlCommand('restart', false, undefined, 'wg1'),
    /wg-quick@wg1/
  );
  const uninstallWg1 = buildUninstallWireguardScript(false, undefined, 'wg1');
  assert.match(uninstallWg1, /rm -f \/etc\/wireguard\/wg1\.conf/);
  assert.match(uninstallWg1, /find \/etc\/wireguard -maxdepth 1 -type f -name '\*\.conf'/);
  assert.match(buildWireguardLogsCommand(50, false, undefined, 'wg1'), /wg-quick@wg1/);
  assert.match(buildPeerLogsCommand(validPubKey, false, undefined, 51821, 'wg1'), /wg show wg1/);
  assert.match(buildWireguardLiveStreamCommand(false, undefined, 'wg1'), /wg-quick@wg1/);
  assert.match(buildPeerLiveStreamCommand(validPubKey, false, undefined, 'wg1'), /wg show wg1/);

  // Reject invalid interface names
  assert.throws(() => buildWireguardStatusCheckCommand(false, undefined, '../evil'));
  assert.throws(() => buildInstallWireguardScript({ interfaceName: 'wg;rm', publicIpOrDomain: '1.2.3.4' }, false));

  // Regression guard: avoid `$(` followed immediately by `((`, which POSIX shells parse as arithmetic `$((`
  assert.ok(!buildWireguardStatusCheckCommand(false, undefined, 'wg0').includes('$(('));
  assert.ok(!buildWireguardStatusCheckCommand(true, 'pass', 'wg0').includes('$(('));
  assert.match(buildWireguardStatusCheckCommand(false, undefined, 'wg0'), /printf 'INTERFACES='/);

  // Regression guard: when INTERFACES= is empty but wg0 is active/configured, keep wg0 in availableInterfaces so next suggestion is wg1
  const emptyIfaceParsed = parseWireguardStatus(`---WG_CHECK_START---
TARGET_IFACE=wg0
INSTALLED=true
WG_QUICK=true
INTERFACES=
HAS_CONFIG=true
CONFIG_DENIED=false
interface: wg0
  public key: 1kG27/rN/B2MJ7vD/QdHdKJZcBKPA0n6NNQgFKgxrGA=
  listening port: 44246
---WG_CONF_START---
[Interface]
Address = 10.7.0.4/24
[Peer]
PublicKey = zgez1gxQND/AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=
Endpoint = 191.222.38.217:51820
AllowedIPs = 10.7.0.0/24
---WG_CHECK_END---`);
  assert.deepEqual(emptyIfaceParsed.availableInterfaces, ['wg0']);
  assert.equal(suggestNextInterfaceName(emptyIfaceParsed.availableInterfaces), 'wg1');

  // Regression guard: awk section matchers must keep escaped brackets and delete supports disabled blocks
  const delCmd = buildDeletePeerCommand('AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=', 'laptop', false, undefined, 'wg0');
  assert.match(delCmd, /\^\\\[Peer\\\]\$/);
  assert.match(delCmd, /\^\\\[Interface\\\]\$/);
  assert.match(delCmd, /# WG_DISABLED_BEGIN/);

  // Regression guard: backup restore rejects non-wireguard prefix directories (e.g. wireguard-evil/)
  const restoreCmd = buildRestoreBackupCommand('wg-backup.tar.gz', false, undefined, 'wg0');
  assert.match(restoreCmd, /\^wireguard\(\/\|\$\)/);
});

test('MTU, PersistentKeepalive, and network stability optimization scripts', () => {
  // Validators
  assert.equal(normalizeMtu(undefined), undefined);
  assert.equal(normalizeMtu(''), undefined);
  assert.equal(normalizeMtu(1380), 1380);
  assert.equal(normalizeMtu('1420'), 1420);
  assert.throws(() => normalizeMtu(1200));
  assert.throws(() => normalizeMtu(1600));
  assert.throws(() => normalizeMtu(1380.5));

  assert.equal(normalizeKeepalive(undefined), 25);
  assert.equal(normalizeKeepalive(15), 15);
  assert.equal(normalizeKeepalive(0), 0);
  assert.throws(() => normalizeKeepalive(-1));
  assert.throws(() => normalizeKeepalive(70000));

  // Status parser reads MTU from [Interface]
  const parsed = parseWireguardStatus(`
---WG_CHECK_START---
TARGET_IFACE=wg0
INSTALLED=true
HAS_CONFIG=true
WG_DOWN
---WG_CONF_START---
[Interface]
Address = 10.7.0.1/24
ListenPort = 51820
MTU = 1380
PrivateKey = SRVPRIV
---WG_CHECK_END---
  `);
  assert.equal(parsed.mtu, 1380);

  // Client config emits MTU and custom keepalive; omits keepalive when 0
  const clientConf = generateClientConfigFile({
    name: 'hp-4g',
    clientPrivateKey: 'PRIV=',
    clientAddress: '10.7.0.2/32',
    serverPublicKey: 'PUB=',
    serverEndpoint: '1.2.3.4:51820',
    allowedIps: '10.7.0.0/24',
    mtu: 1380,
    persistentKeepalive: 15,
  });
  assert.match(clientConf, /MTU = 1380/);
  assert.match(clientConf, /PersistentKeepalive = 15/);

  const noKeepaliveConf = generateClientConfigFile({
    name: 'lan-only',
    clientPrivateKey: 'PRIV=',
    clientAddress: '10.7.0.3/32',
    serverPublicKey: 'PUB=',
    serverEndpoint: '1.2.3.4:51820',
    allowedIps: '10.7.0.0/24',
    persistentKeepalive: 0,
  });
  assert.doesNotMatch(noKeepaliveConf, /MTU =/);
  assert.doesNotMatch(noKeepaliveConf, /PersistentKeepalive/);

  // Install script enables sysctl tuning, BBR check, TCPMSS clamping, and MTU by default
  const installOpt = buildInstallWireguardScript({
    interfaceName: 'wg0',
    publicIpOrDomain: '1.2.3.4',
    serverAddress: '10.7.0.1/24, fd42::1/64',
    mtu: 1380,
  }, true, 'secret');
  assert.match(installOpt, /MTU = 1380/);
  assert.match(installOpt, /net\.core\.rmem_max=26214400/);
  assert.match(installOpt, /net\.ipv4\.tcp_mtu_probing=1/);
  assert.match(installOpt, /net\.ipv4\.conf\.all\.rp_filter=2/);
  assert.match(installOpt, /tcp_bbr/);
  assert.match(installOpt, /TCPMSS --clamp-mss-to-pmtu/);
  assert.match(installOpt, /ip6tables -t mangle -A FORWARD -i wg0/);
  assert.match(installOpt, /sysctl -e -p \/etc\/sysctl\.d\/99-wireguard\.conf/);

  // Install script omits tuning when optimizeNetwork=false
  const installPlain = buildInstallWireguardScript({
    interfaceName: 'wg0',
    publicIpOrDomain: '1.2.3.4',
    serverAddress: '10.7.0.1/24',
    optimizeNetwork: false,
  }, false);
  assert.doesNotMatch(installPlain, /rmem_max/);
  assert.doesNotMatch(installPlain, /TCPMSS/);

  // Existing-server optimizer script is idempotent, dual-stack aware, and safe with sudo pipes
  const optScript = buildOptimizeWireguardNetworkScript({
    interfaceName: 'wg1',
    mtu: 1360,
    hasIpv6: true,
    applySysctl: true,
    applyMssClamping: true,
  }, true, 'secret');
  assert.match(optScript, /sudo touch \/etc\/sysctl\.d\/99-wireguard\.conf/);
  assert.match(optScript, /net\.ipv6\.conf\.all\.forwarding=1/);
  assert.match(optScript, /iptables -t mangle -C FORWARD -i wg1/);
  assert.match(optScript, /ip6tables -t mangle -C FORWARD -o wg1/);
  assert.match(optScript, /awk -v mtu="1360"/);
  assert.match(optScript, /ip link set dev wg1 mtu 1360/);
  assert.match(optScript, /WG_OPTIMIZE_SUCCESS:IFACE=wg1\|MTU=1360/);
  assert.doesNotMatch(optScript, /\| echo 'secret'/);
  assert.throws(() => buildOptimizeWireguardNetworkScript({ interfaceName: 'wg0', mtu: 900 }, false));
});

test('disabled peer parsing, toggle, edit, and rotate key commands', () => {
  const pub1 = 'B'.repeat(43) + '=';
  const pub2 = 'C'.repeat(43) + '=';
  const psk1 = 'D'.repeat(43) + '=';

  const parsed = parseWireguardStatus(`
---WG_CHECK_START---
TARGET_IFACE=wg0
INSTALLED=true
HAS_CONFIG=true
WG_DOWN
---WG_CONF_START---
[Interface]
Address = 10.7.0.1/24
ListenPort = 51820

### Client: aktif-user
[Peer]
PublicKey = ${pub1}
AllowedIPs = 10.7.0.2/32

### Client: paused-user
# WG_DISABLED_BEGIN
# [Peer]
# PublicKey = ${pub2}
# PresharedKey = ${psk1}
# AllowedIPs = 10.7.0.3/32, 192.168.10.0/24
# WG_DISABLED_END
---WG_CHECK_END---
  `);
  assert.equal(parsed.peers.length, 2);
  const paused = parsed.peers.find(p => p.publicKey === pub2);
  assert.ok(paused);
  assert.equal(paused.name, 'paused-user');
  assert.equal(paused.isDisabled, true);
  assert.equal(paused.isActive, false);
  assert.equal(paused.presharedKey, psk1);
  assert.equal(paused.allowedIps, '10.7.0.3/32, 192.168.10.0/24');

  const disableCmd = buildTogglePeerEnabledCommand(pub1, false, true, 'secret', 'wg1');
  assert.match(disableCmd, /wg set wg1 peer/);
  assert.match(disableCmd, /# WG_DISABLED_BEGIN/);
  assert.match(disableCmd, /WG_PEER_DISABLED/);

  const enableCmd = buildTogglePeerEnabledCommand(pub2, true, true, 'secret', 'wg1');
  assert.match(enableCmd, /WG_PEER_ENABLED/);
  assert.match(enableCmd, /preshared-key "\$PSK_TMP"/);

  const editCmd = buildUpdatePeerCommand({
    interfaceName: 'wg0',
    publicKey: pub1,
    name: 'laptop-baru',
    allowedIps: '10.7.0.2/32, 192.168.50.0/24',
  }, true, 'secret');
  assert.match(editCmd, /WG_UPDATE_PEER_SUCCESS:NAME=laptop-baru\|IP=10\.7\.0\.2\/32, 192\.168\.50\.0\/24/);
  assert.match(editCmd, /allowed-ips '10\.7\.0\.2\/32,192\.168\.50\.0\/24'/);
  assert.throws(() => buildUpdatePeerCommand({ publicKey: pub1, name: 'x', allowedIps: 'invalid' }));

  const rotateCmd = buildRotatePeerKeyCommand({
    interfaceName: 'wg0',
    publicKey: pub1,
    name: 'aktif-user',
    allowedIps: '10.7.0.2/32',
    usePresharedKey: true,
  }, true, 'secret');
  assert.match(rotateCmd, /C_PSK=\$\(wg genpsk\)/);
  assert.match(rotateCmd, /WG_ROTATE_PEER_SUCCESS/);

  const rotated = parseRotatePeerOutput(
    `WG_ROTATE_PEER_SUCCESS:NAME=aktif-user|OLD_PUB=${pub1}|PRIV=${psk1}|PUB=${pub2}|PSK=${psk1}|IP=10.7.0.2/32`
  );
  assert.ok(rotated);
  assert.equal(rotated.oldPublicKey, pub1);
  assert.equal(rotated.clientPrivateKey, psk1);
  assert.equal(rotated.clientPublicKey, pub2);
  assert.equal(rotated.presharedKey, psk1);
});

test('client isolation rules in install and optimize scripts', () => {
  const installIso = buildInstallWireguardScript({
    interfaceName: 'wg0',
    publicIpOrDomain: '1.2.3.4',
    isolateClients: true,
  }, false);
  assert.match(installIso, /iptables -I FORWARD 1 -i wg0 -o wg0 -j DROP/);
  assert.match(installIso, /iptables -D FORWARD -i wg0 -o wg0 -j DROP/);

  const optIsoOn = buildOptimizeWireguardNetworkScript({
    interfaceName: 'wg0',
    applySysctl: false,
    applyMssClamping: false,
    isolateClients: true,
    hasIpv6: true,
  }, false);
  assert.match(optIsoOn, /iptables -C FORWARD -i wg0 -o wg0 -j DROP/);
  assert.match(optIsoOn, /ip6tables -I FORWARD 1 -i wg0 -o wg0 -j DROP/);

  const optIsoOff = buildOptimizeWireguardNetworkScript({
    interfaceName: 'wg0',
    applySysctl: false,
    applyMssClamping: false,
    isolateClients: false,
  }, false);
  assert.match(optIsoOff, /while iptables -C FORWARD -i wg0 -o wg0 -j DROP/);
});

test('backup/restore builders, parsers, and path-safety guards', () => {
  assert.match(buildListBackupsCommand(true, 'secret'), /---WG_BACKUPS_START---/);
  const list = parseBackupList(`
---WG_BACKUPS_START---
/etc/wireguard/backups/wg-backup-20270101-120000.tar.gz|2048|1798804800
/etc/wireguard/backups/wg-backup-20270102-120000.tar.gz|4096|1798891200
---WG_BACKUPS_END---
  `);
  assert.equal(list.length, 2);
  assert.equal(list[0]?.filename, 'wg-backup-20270102-120000.tar.gz');
  assert.equal(list[0]?.sizeBytes, 4096);

  assert.match(buildCreateBackupCommand(true, 'secret', 'sebelum-update'), /WG_BACKUP_CREATED:/);
  assert.match(buildDownloadBackupCommand('wg-backup-1.tar.gz', false), /base64/);
  assert.equal(parseBackupBase64('---WG_BACKUP_B64_START---\nH4sI\nAA==\n---WG_BACKUP_B64_END---'), 'H4sIAA==');
  assert.match(buildDeleteBackupCommand('wg-backup-1.tar.gz', false), /WG_BACKUP_DELETED/);
  assert.match(buildRestoreBackupCommand('wg-backup-1.tar.gz', true, 'secret', 'wg0'), /wg-pre-restore-/);
  assert.match(buildRestoreFromBase64Command('H4sIAA==', false, undefined, 'wg0'), /WG_RESTORE_SUCCESS:upload/);

  assert.throws(() => buildDownloadBackupCommand('../evil.tar.gz', false));
  assert.throws(() => buildRestoreBackupCommand('not-an-archive.zip', false));
  assert.throws(() => buildRestoreFromBase64Command('not valid base64!!!', false));
});

test('health check parser and traffic byte helpers', () => {
  const cmd = buildHealthCheckCommand(true, 'secret', 'wg0', 51820, true);
  assert.match(cmd, /---WG_HEALTH_START---/);
  assert.match(cmd, /IP_FORWARD_V6=/);
  assert.match(cmd, /CLIENT_ISOLATION=/);

  const result = parseHealthCheckOutput(`
---WG_HEALTH_START---
IP_FORWARD_V4=1
IP_FORWARD_V6=1
MTU_ACTIVE=1380
TCP_CC=bbr
RMEM_MAX=26214400
MTU_PROBING=1
RP_FILTER=2
LISTEN_SOCKET=yes
NAT_MASQ=yes
FWD_ACCEPT=yes
TCPMSS_RULE=no
CLIENT_ISOLATION=yes
FIREWALL_PORT=ufw_open
---WG_HEALTH_END---
  `);
  assert.equal(result.clientIsolationActive, true);
  assert.equal(result.summary.fail, 0);
  assert.equal(result.summary.warn, 1);
  assert.equal(result.items.find(i => i.id === 'tcpmss')?.status, 'warn');
  assert.equal(result.items.find(i => i.id === 'tcp_cc')?.status, 'ok');

  assert.equal(parseTransferBytes('2.00 KiB received'), 2048);
  assert.equal(parseTransferBytes('1.5 MiB sent'), Math.round(1.5 * 1024 * 1024));
  assert.equal(parseTransferBytes('100 B received'), 100);
  assert.equal(parseTransferBytes(undefined), 0);
  assert.equal(formatBytes(0), '0 B');
  assert.equal(formatBytes(2048), '2.00 KiB');
});

test('regression guards: awk escapes, tar link blocking, POSIX health check, delete/update safety, and client mode', () => {
  const pkA = 'AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=';
  const pkB = 'BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB=';

  // No raw CR/TAB bytes emitted inside awk scripts
  const scripts = [
    buildOptimizeWireguardNetworkScript({ interfaceName: 'wg0', mtu: 1380, isolateClients: true }, false),
    buildDeletePeerCommand(pkA, 'alice', false, undefined, 'wg0'),
    buildTogglePeerEnabledCommand(pkA, false, false, undefined, 'wg0'),
    buildTogglePeerEnabledCommand(pkA, true, false, undefined, 'wg0'),
    buildUpdatePeerCommand({ interfaceName: 'wg0', publicKey: pkB, name: 'bob-new', allowedIps: '10.99.0.3/32' }, false),
    buildRotatePeerKeyCommand({ interfaceName: 'wg0', publicKey: pkA, name: 'alice', allowedIps: '10.99.0.2/32' }, false),
  ];
  for (const s of scripts) {
    assert.equal(s.includes('\r'), false, 'Emitted script must not contain raw CR byte');
    assert.equal(s.includes('\t'), false, 'Emitted script must not contain raw TAB byte');
  }

  // Restore commands block symlinks/hardlinks/device nodes/FIFOs and validate temp path
  assert.match(buildRestoreBackupCommand('wg-backup-20270101.tar.gz', false, undefined, 'wg0'), /tar -tvzf.*grep -Eq '\^\[lhcbps\]'/);
  assert.match(buildRestoreFromBase64Command('H4sIAA==', false, undefined, 'wg0'), /tar -tvzf.*grep -Eq '\^\[lhcbps\]'/);
  const fileRestore = buildRestoreFromFileCommand('/tmp/boba-wg-restore-12345.tar.gz', false, undefined, 'wg0');
  assert.match(fileRestore, /tar -tvzf.*grep -Eq '\^\[lhcbps\]'/);
  assert.throws(() => buildRestoreFromFileCommand('/etc/passwd', false));

  // Delete peer named like interface must not blindly rm /etc/wireguard/wg0.conf
  const delWg0 = buildDeletePeerCommand(pkA, 'wg0', false, undefined, 'wg0');
  assert.match(delWg0, /ListenPort/);
  assert.doesNotMatch(delWg0, /rm -f "\/root\/wg0\.conf" "\/etc\/wireguard\/clients\/wg0\.conf" "\/etc\/wireguard\/wg0\.conf"/);

  // Health check uses POSIX-safe regexes (no GNU \b)
  const hc = buildHealthCheckCommand(false, undefined, 'wg0', 51820, true);
  assert.equal(hc.includes('\\b'), false, 'Health check must not contain GNU-only \\b');
  assert.match(hc, /TCPMSS_RULE_V6=/);
  assert.match(hc, /netstat -uln/);

  // Install script handles point-to-point routes (`default dev ppp0 scope link`)
  const inst = buildInstallWireguardScript({
    interfaceName: 'wg0',
    serverAddress: '10.8.0.1/24',
    listenPort: 51820,
    publicIpOrDomain: '1.2.3.4',
    dns: '1.1.1.1',
  }, false);
  assert.match(inst, /\$i=="dev"/);
  assert.match(inst, /99-wireguard\.conf/);

  // Update peer uses next_comments so renaming peer #2 won't orphan ### Client: bob on peer #1
  const upd = buildUpdatePeerCommand({ interfaceName: 'wg0', publicKey: pkB, name: 'bob-renamed', allowedIps: '10.99.0.3/32' }, false);
  assert.match(upd, /next_comments/);

  // parseWireguardStatus: ignore [Interface] comment, don't bleed bob's name into unnamed peer #1
  const parsed = parseWireguardStatus(`
HAS_CONFIG=1
---WG_CONF_START---
[Interface]
# Auto generated server
Address = 10.99.0.1/24
ListenPort = 51820
[Peer]
PublicKey = ${pkA}
AllowedIPs = 10.99.0.2/32
### Client: bob
[Peer]
PublicKey = ${pkB}
AllowedIPs = 10.99.0.3/32
---WG_CHECK_END---
  `);
  assert.equal(parsed.peers.length, 2);
  assert.equal(parsed.peers[0]?.name.startsWith('User-1'), true);
  assert.equal(parsed.peers[1]?.name, 'bob');

  // Client-mode stopped config without ListenPort reports listenPort = 0
  const clientParsed = parseWireguardStatus(`
HAS_CONFIG=1
---WG_CONF_START---
[Interface]
Address = 10.7.0.4/24
[Peer]
PublicKey = ${pkA}
Endpoint = 198.51.100.10:51820
AllowedIPs = 10.7.0.0/24
---WG_CHECK_END---
  `);
  assert.equal(clientParsed.mode, 'client');
  assert.equal(clientParsed.listenPort, 0);
});
