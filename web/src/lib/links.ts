import { PUBLIC_REPO_URL } from '$env/static/public';

/** Source repository, set at build time with PUBLIC_REPO_URL. Empty when not set. */
export const repoUrl: string = PUBLIC_REPO_URL ?? '';
