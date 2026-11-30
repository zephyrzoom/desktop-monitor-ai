import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

export interface MonitorStatusPayload {
  monitors: { name: string; status: string; error?: string }[]
  isPaused: boolean
}

export interface AnalysisProgressPayload {
  step: string
  current: number
  total: number
}

/** 后端唯一的分析任务：daily / rerun / summary / scheduled，target 为日期或周期标签 */
export interface AnalysisStatusPayload {
  kind: 'daily' | 'rerun' | 'summary' | 'scheduled'
  target: string
  /** 已请求取消，任务正在收尾 */
  cancelling?: boolean
}

/** 设置页当前表单里的 AI 接口参数（可能尚未保存） */
export type ModelQuery = {
  apiKey: string
  baseUrl: string
  customHeaders: string
}

/** 模型验证参数：在接口参数之外带上当前选择的模型 */
export type ModelValidationQuery = {
  apiKey: string
  baseUrl: string
  customHeaders: string
  model: string
}

/** 一次真实对话请求的验证结果（失败也作为正常返回，ok=false） */
export interface ModelValidation {
  ok: boolean
  message: string
  latencyMs: number
  /** 服务端回显的实际模型名，中转服务可能映射成别的名字 */
  model: string | null
  httpStatus: number | null
}

/**
 * 模型列表查询结果。
 *
 * `supported = false` 表示服务端没有实现 `GET /models`（多见于企业网关、
 * 代码助手代理），属于能力缺失而非配置错误，前端按「手动填写」处理即可。
 */
export interface ModelCatalog {
  models: string[]
  supported: boolean
  message: string
}

export interface RerunResult {
  status: string
  total: number
  succeeded: number
  /** 其中原本没有日报、本次补上的天数（其余为覆盖重写） */
  filled: number
  /** 用户中途取消，已完成的日期仍然有效 */
  cancelled?: boolean
}

/** 一次过期数据清理的统计结果 */
export interface CleanupResult {
  retentionDays: number
  /** 早于该本地日期（不含）的数据被清理 */
  cutoff: string
  deletedRecords: number
  deletedWindows: number
  deletedTasks: number
  deletedFiles: number
  deletedDirs: number
  failedFiles: number
}

/**
 * 订阅后端事件，返回取消订阅函数。
 * 组件卸载可能早于 listen() 完成，这里用 disposed 标记避免泄漏监听。
 */
function subscribe<T>(event: string, callback: (payload: T) => void): () => void {
  let unlisten: UnlistenFn | null = null
  let disposed = false

  void listen<T>(event, (e) => callback(e.payload)).then((fn) => {
    if (disposed) {
      fn()
    } else {
      unlisten = fn
    }
  })

  return () => {
    disposed = true
    unlisten?.()
  }
}

export const api = {
  // 监控控制
  getMonitorStatus: () => invoke<MonitorStatusPayload>('monitor_status'),
  startMonitor: () => invoke<MonitorStatusPayload>('monitor_start'),
  stopMonitor: () => invoke<MonitorStatusPayload>('monitor_stop'),
  onMonitorStatusChanged: (callback: (status: MonitorStatusPayload) => void) =>
    subscribe<MonitorStatusPayload>('monitor:statusChanged', callback),

  // 数据查询
  getScreenshots: (date: string) => invoke<unknown[]>('data_screenshots', { date }),
  getActiveWindows: (date: string) => invoke<unknown[]>('data_active_windows', { date }),
  getDailyAnalysis: (date: string) => invoke<unknown>('data_daily_analysis', { date }),
  getPeriodicSummary: (periodType: 'quarter' | 'year', periodLabel: string) =>
    invoke<unknown>('data_periodic_summary', { periodType, periodLabel }),
  getTodayStats: (date: string) => invoke<unknown>('data_today_stats', { date }),

  // AI 分析
  /** 查询后端当前任务，窗口重载后也能恢复「正在分析」的显示 */
  getAnalysisStatus: () => invoke<AnalysisStatusPayload | null>('analysis_status'),
  /** 手动终止当前分析；已完成的部分保留，不会写入半成品日报 */
  cancelAnalysis: () => invoke<{ status: string }>('analysis_cancel'),
  triggerAnalysis: (date: string) =>
    invoke<{ status: string; date: string }>('analysis_trigger', { date }),
  /** 批量补算/重算：days 为 null 表示全部历史；范围内缺失的补上、已有的覆盖 */
  rerunAnalysis: (days: number | null) => invoke<RerunResult>('analysis_rerun', { days }),
  triggerPeriodicSummary: (periodLabel: string) =>
    invoke<{ status: string; periodLabel: string }>('summary_trigger', { periodLabel }),
  onAnalysisProgress: (callback: (progress: AnalysisProgressPayload) => void) =>
    subscribe<AnalysisProgressPayload>('analysis:status', callback),
  /** 任务生命周期：前端据此锁定所有触发入口，定时分析也能被看见 */
  onAnalysisStarted: (callback: (status: AnalysisStatusPayload) => void) =>
    subscribe<AnalysisStatusPayload>('analysis:started', callback),
  /** 用户已请求取消，任务正在收尾 */
  onAnalysisCancelling: (callback: (status: AnalysisStatusPayload) => void) =>
    subscribe<AnalysisStatusPayload>('analysis:cancelling', callback),
  onAnalysisFinished: (callback: (status: AnalysisStatusPayload | null) => void) =>
    subscribe<AnalysisStatusPayload | null>('analysis:finished', callback),
  onAnalysisComplete: (callback: (date: string) => void) =>
    subscribe<string>('analysis:result', callback),
  /** 定时任务自动生成季度/年度汇总后通知，payload 为周期标签（如 2026-Q3 / 2025） */
  onSummaryGenerated: (callback: (periodLabel: string) => void) =>
    subscribe<string>('summary:result', callback),

  // 配置
  getConfig: () => invoke<unknown>('config_get'),
  setConfig: (key: string, value: unknown) => invoke<unknown>('config_set', { key, value }),
  getActiveBackend: () => invoke<string>('storage_active_backend'),
  /** 拉取 OpenAI 兼容 /models 接口的可用模型；参数缺省时读已保存的配置 */
  listModels: (query?: ModelQuery) =>
    invoke<ModelCatalog>('analysis_list_models', query ?? {}),
  /** 真实调用一次对话接口，验证当前选择的模型能否正常使用 */
  validateModel: (query: ModelValidationQuery) =>
    invoke<ModelValidation>('analysis_validate_model', query),

  // 系统
  openPath: (filePath: string) => invoke<void>('system_open_path', { path: filePath }),
  getScreenshotsDir: () => invoke<string>('system_get_screenshots_dir'),
  /** 立即按「数据保留天数」清理一次过期截图与记录 */
  runCleanup: () => invoke<CleanupResult>('cleanup_run'),
  quit: () => invoke<void>('app_quit')
}

export type Api = typeof api
