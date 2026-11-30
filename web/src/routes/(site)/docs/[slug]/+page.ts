import { error } from '@sveltejs/kit';
import { order, render, titles } from '$lib/docs';

export const entries = () => order.map((slug) => ({ slug }));

export function load({ params }) {
  const html = render(params.slug);
  if (html === undefined) error(404, 'Not found');
  return { html, title: titles[params.slug], slug: params.slug };
}
