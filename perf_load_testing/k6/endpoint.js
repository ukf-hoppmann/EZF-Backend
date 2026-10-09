import http from 'k6/http';
import { check, sleep } from 'k6';
import { Trend, Counter } from 'k6/metrics';

const TARGET = __ENV.TARGET_ENDPOINT || 'getPatientList';
const BASE_URL = (__ENV.BASE_URL || 'http://127.0.0.1:8081').replace(/\/+$/, '');
const VUS = Number(__ENV.VUS || 100);
const HOLD_SECONDS = Number(__ENV.HOLD_SECONDS || 60);
const RAMP_SECONDS = Number(__ENV.RAMP_SECONDS || 15);
const SLEEP_SECONDS = Number(__ENV.SLEEP_SECONDS || 0.01);

const endpointDuration = new Trend('endpoint_duration', true);
const targetRequests = new Counter('target_requests');
const overloadResponses = new Counter('overload_responses');
const pluginRejectionResponses = new Counter('plugin_rejection_responses');
const serverErrorResponses = new Counter('server_error_responses');

// Capacity-sizing runs must finish even when the backend starts rejecting work: those
// rejections are measurements, not a reason to abort the matrix. Opt into pass/fail gates only
// for a dedicated acceptance run with ENFORCE_THRESHOLDS=1.
const thresholds = {};
if (__ENV.ENFORCE_THRESHOLDS === '1') {
  thresholds.http_req_failed = ['rate<0.01'];
  thresholds.checks = ['rate>0.99'];
  if (__ENV.MAX_P95_MS) {
    thresholds.endpoint_duration = [`p(95)<${Number(__ENV.MAX_P95_MS)}`];
  }
}

export const options = {
  scenarios: {
    load: {
      executor: 'ramping-vus',
      startVUs: 0,
      stages: [
        { duration: `${RAMP_SECONDS}s`, target: VUS },
        { duration: `${HOLD_SECONDS}s`, target: VUS },
        { duration: `${RAMP_SECONDS}s`, target: 0 },
      ],
      gracefulRampDown: '10s',
    },
  },
  thresholds,
  summaryTrendStats: ['avg', 'min', 'med', 'max', 'p(90)', 'p(95)', 'p(99)'],
};

const patientId = __ENV.PATIENT_ID || '00000000-0000-0000-0000-000000000001';
const processId = __ENV.PT_PROCESS_ID || '00000000-0000-0000-0000-000000000001';
const processValueId = __ENV.PT_PROCESS_VALUE_ID || processId;
const formId = __ENV.PT_FORM_ID || '00000000-0000-0000-0000-000000000001';
const parentFormValueId = __ENV.PT_PARENT_FORM_VALUE_ID || processValueId;
const childFormValueId = __ENV.PT_CHILD_FORM_VALUE_ID || '';
const fieldId = __ENV.PT_FIELD_ID || '00000000-0000-0000-0000-000000000001';
const viewTable = __ENV.PT_VIEW_TABLE || 'patients';

let persistPatientBody = null;
let processTemplateBody = null;
let processFormBody = null;
let recursiveProcessFormBody = null;
let exportQuery = null;
let importQuery = null;
let variantFilterBody = null;
let variantWarmupDone = false;

if (__ENV.PERSIST_PATIENT_BODY_FILE) {
  persistPatientBody = open(__ENV.PERSIST_PATIENT_BODY_FILE);
}
if (__ENV.PT_TEMPLATE_BODY_FILE) {
  processTemplateBody = open(__ENV.PT_TEMPLATE_BODY_FILE);
}
if (__ENV.PT_FORM_BODY_FILE) {
  processFormBody = open(__ENV.PT_FORM_BODY_FILE);
}
if (__ENV.PT_RECURSIVE_FORM_BODY_FILE) {
  recursiveProcessFormBody = open(__ENV.PT_RECURSIVE_FORM_BODY_FILE);
}
if (__ENV.PT_EXPORT_QUERY) {
  exportQuery = __ENV.PT_EXPORT_QUERY;
}
if (__ENV.PT_IMPORT_QUERY) {
  importQuery = __ENV.PT_IMPORT_QUERY;
}
if (__ENV.VARIANT_FILTER_BODY_FILE) {
  variantFilterBody = open(__ENV.VARIANT_FILTER_BODY_FILE);
}

const variantPatientIds = (__ENV.SNV_PATIENT_IDS || patientId)
  .split(',')
  .map((value) => value.trim())
  .filter(Boolean);

const sessionTokens = (TARGET === 'auth-refresh'
  ? (__ENV.REFRESH_SID_TOKENS || __ENV.REFRESH_SID_TOKEN || '')
  : (__ENV.SID_TOKENS || __ENV.SID_TOKEN || ''))
  .split(',')
  .map((value) => value.trim())
  .filter(Boolean);

if (sessionTokens.length === 0) {
  throw new Error(
    'Missing session cookie. Provide SID_TOKEN/SID_TOKENS; auth-refresh requires REFRESH_SID_TOKEN(S).'
  );
}

function sessionToken() {
  const index = Math.max(0, (__VU - 1) % sessionTokens.length);
  return sessionTokens[index];
}

function params(contentType = 'application/json') {
  return {
    headers: contentType ? { 'Content-Type': contentType } : {},
    cookies: { sid_token: sessionToken() },
    tags: { endpoint: TARGET },
  };
}

function encodedQuery(query) {
  return `${BASE_URL}?query=${encodeURIComponent(query)}`;
}

function postJson(path, body) {
  return http.post(`${BASE_URL}${path}`, body, params());
}

function getPath(path) {
  return http.get(`${BASE_URL}${path}`, params(null));
}

function loadVariantSession() {
  const body = JSON.stringify({ patient_ids: variantPatientIds });
  const response = http.post(`${BASE_URL}/loadSnvData`, body, {
    ...params(),
    tags: { endpoint: 'variant-session-warmup', target_endpoint: TARGET },
  });

  check(response, {
    'variant warmup accepted': (r) => r.status >= 200 && r.status < 300,
  });
}

function requestTarget() {
  switch (TARGET) {
    case 'getPatientList':
      return getPath('/getPatientList?query=' + encodeURIComponent('table=patients'));

    case 'getTableRowCount':
      return getPath('/getTableRowCount?query=' + encodeURIComponent('table=patients'));

    case 'persistPatient':
      if (!persistPatientBody) {
        throw new Error('PERSIST_PATIENT_BODY_FILE is required for persistPatient.');
      }
      return postJson('/persistPatient', persistPatientBody);

    case 'isAuthenticated':
    case 'auth-refresh':
      return getPath('/isAuthenticated');

    case 'getProcessListById':
      return getPath(
        '/getProcessListById?query=' +
          encodeURIComponent(`template=false&pid=${processId}`)
      );

    case 'getProcessById':
      return getPath(
        '/getProcessById?query=' +
          encodeURIComponent(`template=false&pid=${processId}`)
      );

    case 'getFormById':
      return getPath(
        '/getFormById?query=' +
          encodeURIComponent(`template=false&pid=${processId}&fid=${formId}`)
      );

    case 'getRecursiveFormById': {
      const child = childFormValueId ? `&cfvid=${childFormValueId}` : '';
      return getPath(
        '/getRecursiveFormById?query=' +
          encodeURIComponent(
            `pid=${processValueId}&fid=${formId}&pfvid=${parentFormValueId}${child}`
          )
      );
    }

    case 'getFieldExtension':
      return getPath(
        '/getFieldExtension?query=' +
          encodeURIComponent(
            `formid=${formId}&fieldid=${fieldId}&optionnames=${__ENV.PT_OPTION_NAMES || 'value'}`
          )
      );

    case 'getViewByProcessIdRowCount':
      return getPath(
        '/getViewByProcessIdRowCount?query=' +
          encodeURIComponent(
            `table=${viewTable}&pid=${processId}`
          )
      );

    case 'getViewByProcessId':
      return getPath(
        '/getViewByProcessId?query=' +
          encodeURIComponent(
            `table=${viewTable}&pid=${processId}`
          )
      );

    case 'persistProcessTemplate':
      if (!processTemplateBody) {
        throw new Error('PT_TEMPLATE_BODY_FILE is required.');
      }
      return postJson('/persistProcessTemplate', processTemplateBody);

    case 'persistProcessForm':
      if (!processFormBody) {
        throw new Error('PT_FORM_BODY_FILE is required.');
      }
      return postJson('/persistProcessForm', processFormBody);

    case 'persistRecursiveProcessForm':
      if (!recursiveProcessFormBody) {
        throw new Error('PT_RECURSIVE_FORM_BODY_FILE is required.');
      }
      return postJson('/persistRecursiveProcessForm', recursiveProcessFormBody);

    case 'exportDataset':
      if (!exportQuery) {
        throw new Error('PT_EXPORT_QUERY is required.');
      }
      return postJson(
        `/exportDataset?query=${encodeURIComponent(exportQuery)}`,
        ''
      );

    case 'importDataset':
      if (!importQuery) {
        throw new Error('PT_IMPORT_QUERY is required.');
      }
      return postJson(
        `/importDataset?query=${encodeURIComponent(importQuery)}`,
        ''
      );

    case 'getSnvCache': {
      if (!variantWarmupDone) {
        loadVariantSession();
        variantWarmupDone = true;
      }
      return getPath('/getSnvCache');
    }

    case 'loadSnvData':
      return postJson(
        '/loadSnvData',
        JSON.stringify({ patient_ids: variantPatientIds })
      );

    case 'filterSnvData': {
      if (!variantWarmupDone) {
        loadVariantSession();
        variantWarmupDone = true;
      }
      return postJson('/filterSnvData', variantFilterBody || JSON.stringify({}));
    }

    default:
      throw new Error(`Unsupported TARGET_ENDPOINT: ${TARGET}`);
  }
}

export default function () {
  const response = requestTarget();
  targetRequests.add(1, { endpoint: TARGET });
  endpointDuration.add(response.timings.duration, { endpoint: TARGET });

  if (response.status === 503) {
    overloadResponses.add(1, { endpoint: TARGET });
  }
  // PluginHost overload maps to 503 today; include 429 as well for rate-limit middleware or
  // future API mappings. This is the client-visible rejection count, not the internal host counter.
  if (response.status === 429 || response.status === 503) {
    pluginRejectionResponses.add(1, { endpoint: TARGET });
  }
  if (response.status >= 500) {
    serverErrorResponses.add(1, { endpoint: TARGET });
  }

  check(response, {
    'status is 2xx': (r) => r.status >= 200 && r.status < 300,
  });

  if (SLEEP_SECONDS > 0) {
    sleep(SLEEP_SECONDS);
  }
}
