import type {
  AuthResponse,
  CountryMacroProfile,
  CreateExperimentResponse,
  ExperimentBranchInput,
  IngestedCountrySummary,
  ModelMetadata,
  ReproducibilityCheckReport,
  RunDetailResponse,
  RunStatusRecord,
  WorldDetailResponse,
  WorldEntitiesResponse,
  WorldMetadata,
} from "../types/api";

const API_BASE = import.meta.env.VITE_API_BASE ?? "/api/v1";

export class ApiClientError extends Error {
  status: number;
  code: string;

  constructor(status: number, code: string, message: string) {
    super(message);
    this.status = status;
    this.code = code;
  }
}

async function request<T>(
  path: string,
  options: RequestInit = {},
  token?: string | null
): Promise<T> {
  const headers = new Headers(options.headers);
  if (options.body && !headers.has("Content-Type")) {
    headers.set("Content-Type", "application/json");
  }
  if (token) {
    headers.set("Authorization", `Bearer ${token}`);
  }

  const res = await fetch(`${API_BASE}${path}`, { ...options, headers });
  const text = await res.text();
  const data = text ? JSON.parse(text) : {};

  if (!res.ok) {
    throw new ApiClientError(
      res.status,
      data.code ?? "HTTP_ERROR",
      data.error ?? `Request failed (${res.status})`
    );
  }
  return data as T;
}

export const worldosApi = {
  register(payload: {
    email: string;
    display_name: string;
    password: string;
    workspace_name: string;
    universe_kind: string;
  }): Promise<AuthResponse> {
    return request<AuthResponse>("/auth/register", {
      method: "POST",
      body: JSON.stringify(payload),
    });
  },

  login(payload: { email: string; password: string }): Promise<AuthResponse> {
    return request<AuthResponse>("/auth/login", {
      method: "POST",
      body: JSON.stringify(payload),
    });
  },

  listModels(token: string): Promise<ModelMetadata[]> {
    return request<ModelMetadata[]>("/models", {}, token);
  },

  listWorlds(token: string): Promise<WorldMetadata[]> {
    return request<WorldMetadata[]>("/worlds", {}, token);
  },

  createSyntheticBaseline(
    token: string,
    payload: { name: string; description?: string; immutable?: boolean }
  ): Promise<WorldDetailResponse> {
    return request<WorldDetailResponse>(
      "/worlds/synthetic-baseline",
      { method: "POST", body: JSON.stringify(payload) },
      token
    );
  },

  getWorldDetail(token: string, worldId: string): Promise<WorldDetailResponse> {
    return request<WorldDetailResponse>(`/worlds/${worldId}`, {}, token);
  },

  getWorldEntities(token: string, worldId: string): Promise<WorldEntitiesResponse> {
    return request<WorldEntitiesResponse>(`/worlds/${worldId}/entities`, {}, token);
  },

  cloneWorld(
    token: string,
    worldId: string,
    payload: { name: string; description?: string; fork_tick?: number }
  ): Promise<WorldMetadata> {
    return request<WorldMetadata>(
      `/worlds/${worldId}/clone`,
      { method: "POST", body: JSON.stringify(payload) },
      token
    );
  },

  createExperiment(
    token: string,
    payload: {
      name: string;
      baseline_world_id: string;
      fork_tick?: number;
      model_id: string;
      model_version: string;
      horizon_ticks: number;
      seed: number;
      snapshot_interval?: number;
      scenarios: ExperimentBranchInput[];
    }
  ): Promise<CreateExperimentResponse> {
    return request<CreateExperimentResponse>(
      "/experiments",
      { method: "POST", body: JSON.stringify(payload) },
      token
    );
  },

  listRuns(token: string, worldId?: string): Promise<RunStatusRecord[]> {
    const q = worldId ? `?world_id=${encodeURIComponent(worldId)}` : "";
    return request<RunStatusRecord[]>(`/runs${q}`, {}, token);
  },

  getRunDetail(token: string, runId: string): Promise<RunDetailResponse> {
    return request<RunDetailResponse>(`/runs/${runId}`, {}, token);
  },

  reproduceRun(token: string, runId: string): Promise<ReproducibilityCheckReport> {
    return request<ReproducibilityCheckReport>(
      `/runs/${runId}/reproduce`,
      { method: "POST" },
      token
    );
  },

  ingestCountry(token: string, countryIso3: string): Promise<CountryMacroProfile> {
    return request<CountryMacroProfile>(
      "/intelligence/ingest",
      { method: "POST", body: JSON.stringify({ country_iso3: countryIso3 }) },
      token
    );
  },

  listIngestedCountries(token: string): Promise<IngestedCountrySummary[]> {
    return request<IngestedCountrySummary[]>("/intelligence/countries", {}, token);
  },

  getCountryProfile(token: string, countryIso3: string): Promise<CountryMacroProfile> {
    return request<CountryMacroProfile>(`/intelligence/countries/${countryIso3}`, {}, token);
  },

  createWorldFromCountry(
    token: string,
    payload: { country_iso3: string; name?: string }
  ): Promise<WorldDetailResponse> {
    return request<WorldDetailResponse>(
      "/worlds/from-country",
      { method: "POST", body: JSON.stringify(payload) },
      token
    );
  },
};
